use std::path::Path;

use bevy_ecs::resource::Resource;
use bevy_ecs::world::{Mut, World};
use campfire_common::{ErrorReport, Tick};
use campfire_protocol::{Journal, JournalShape, SessionId};
use campfire_runner::Session;
use campfire_store::EXIT_WAIT;
use campfire_threads::Unanswered;
use tracing::{error, info, warn};

use crate::client::client_layout::ClientLayout;
use crate::client::report_dir::ReportDir;
use crate::error::JournalRefusal;
use crate::messages::journal_command::ReportKey;
use crate::server::journal_watch::JournalWatch;
use crate::server::report_thread::{ReportDone, ReportJob, ReportLog, ReportThread};
use crate::server::server_dir::ServerDir;

/// A local server's reports of its log, each a player asked of the tick its client drew: the
/// data directory of the client whose reports they are, the ticks the log has yet to reach, the
/// reports whose records the journal has yet to sync, and the thread that writes their logs
/// (08-sessions.md, The log is the local server's, published at the report's tick).
#[derive(Resource, Debug)]
pub struct Reports {
    layout: ClientLayout,
    asked: Vec<ReportKey>,
    pending: Vec<PendingReport>,
    thread: ReportThread,
}

/// A report whose tick the log reached: the report, the records the journal had taken, the
/// bytes of the journal's file they end at, and the journal's shape there.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PendingReport {
    key: ReportKey,
    records: u64,
    bytes: u64,
    shape: JournalShape,
}

impl Reports {
    /// The reports of the client of the data directory `layout`, none asked yet.
    pub fn new(layout: ClientLayout) -> Self {
        Self {
            layout,
            asked: Vec::new(),
            pending: Vec::new(),
            thread: ReportThread::start(),
        }
    }

    /// Whether no report waits for the log or for the journal.
    pub(crate) const fn is_empty(&self) -> bool {
        self.asked.is_empty() && self.pending.is_empty()
    }

    /// Copies the published log at `source`, which a replay of `session` replays, into the folder
    /// of the report `key`, on the reports' thread, as a report of a replay holds the log that
    /// replays it (08-sessions.md, The client opens a report).
    pub fn copy_replayed(&mut self, key: ReportKey, session: SessionId, source: &Path) {
        let log = ReportLog::Replayed {
            source: source.to_owned(),
        };
        Self::send(&mut self.thread, self.layout.report_dir(session, key), log);
    }

    /// Logs each report's log the thread wrote, then marks each report whose tick the log ran
    /// and sends the thread the log so far of each whose records the journal synced, the last
    /// segment's seed revealed, which it writes as `SessionDir::publish_into` publishes a log.
    pub fn publish(world: &mut World) {
        world.resource_scope(|world, mut reports: Mut<'_, Self>| {
            while let Some(done) = reports.thread.take() {
                Self::log_written(&done);
            }
            let Some(durable) =
                (world.get_resource::<JournalWatch>()).map(|watch| watch.0.durable())
            else {
                return;
            };
            if reports.is_empty() {
                return;
            }
            let mut session = world.resource_mut::<Session>();
            let next = session.log().next_tick();
            // A checkpoint begun puts its record's start in the journal before its end, which
            // its snapshot's write holds back; a report marked between them would end inside it,
            // which no file holds, so it waits for the frame the record lands in.
            let between = session.log().begun_checkpoint().is_some();
            if !between && let Some(journal) = session.journal_mut() {
                reports.mark(next, journal);
            }
            let session = world.resource::<Session>();
            let id = session.log().session_id();
            let server = world.resource::<ServerDir>().layout();
            let Self {
                layout,
                pending,
                thread,
                ..
            } = &mut *reports;
            for report in pending.extract_if(.., |report| report.records <= durable) {
                let log = ReportLog::Journal {
                    layout: server.clone(),
                    session: id,
                    revealed: session.seed_for(&report.shape).clone(),
                    shape: report.shape,
                    bytes: report.bytes,
                };
                Self::send(thread, layout.report_dir(id, report.key), log);
            }
        });
    }

    /// Sends `thread` the log `log` of the report of the folder `dir`; logs it refused when
    /// `ReportThread::QUEUE` reports wait.
    fn send(thread: &mut ReportThread, dir: ReportDir, log: ReportLog) {
        if let Err(dir) = thread.send(ReportJob { dir, log }) {
            let most = ReportThread::QUEUE;
            error!(file = %dir.log().display(), most, "too many reports wait for the disk, so the report holds no log");
        }
    }

    fn log_written(done: &ReportDone) {
        let file = done.job.dir.log();
        match (&done.result, &done.job.log) {
            (Ok(()), ReportLog::Journal { .. }) => {
                info!(file = %file.display(), "wrote the log so far into the report");
            }
            (Ok(()), ReportLog::Replayed { .. }) => {
                info!(file = %file.display(), "wrote the replayed log into the report");
            }
            (Err(problem), _) => {
                error!(file = %file.display(), error = %ErrorReport::of(problem), "could not write the log into the report");
            }
        }
    }

    /// Takes the report `key`, of the last tick its client ran, which a predicting client runs
    /// before the server; why not, on a server of no reports or of no journal.
    pub(crate) fn take(world: &mut World, key: ReportKey) -> Result<(), JournalRefusal> {
        if !world.contains_resource::<Self>() {
            return Err(JournalRefusal::NoData);
        }
        if world.resource::<Session>().journal().is_none() {
            return Err(JournalRefusal::NoData);
        }
        world.resource_mut::<Self>().asked.push(key);
        Ok(())
    }

    /// Drops each report whose tick the log has yet to reach, as a load went back to a save and
    /// the log will reach that tick in another history than the one the client drew; logs each.
    pub(crate) fn loaded(world: &mut World) {
        let Some(mut reports) = world.get_resource_mut::<Self>() else {
            return;
        };
        for key in reports.asked.drain(..) {
            warn!(tick = %key.tick, take = key.take, "a load dropped a report the log had yet to reach");
        }
    }

    /// Marks each report whose tick the log ran, before its next tick `next`, as pending on the
    /// records `journal` took, which it hands its writer.
    pub(crate) fn mark(&mut self, next: Tick, journal: &mut Journal) {
        if !self.asked.iter().any(|key| key.tick < next) {
            return;
        }
        journal.flush();
        let (records, bytes) = (journal.written(), journal.file_len());
        let pending = &mut self.pending;
        self.asked.retain(|&key| {
            let reached = key.tick < next;
            if reached {
                pending.push(PendingReport {
                    key,
                    records,
                    bytes,
                    shape: journal.shape().clone(),
                });
            }
            !reached
        });
    }
}

/// A stopping server writes the reports on their thread, waiting `EXIT_WAIT` at most, then
/// leaves the thread inside its write (02-engine-core.md, An exit waits two seconds for a disk);
/// a report it did not write its log into, as the session ended before the log reached its tick,
/// the journal synced it or the disk answered, is logged.
impl Drop for Reports {
    fn drop(&mut self) {
        let settled = self
            .thread
            .settle(EXIT_WAIT, |done| Self::log_written(&done));
        if let Err(Unanswered { waited }) = settled {
            error!(
                ?waited,
                "the server stopped before the disk took a report's log"
            );
        }
        let asked = self.asked.iter();
        for key in asked.chain(self.pending.iter().map(|report| &report.key)) {
            warn!(tick = %key.tick, take = key.take, "the server stopped before it wrote a report's log");
        }
    }
}

#[cfg(test)]
mod tests;
