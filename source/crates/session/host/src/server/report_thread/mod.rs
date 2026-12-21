use std::collections::VecDeque;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use campfire_protocol::{JournalShape, ServerSeed, SessionId, SessionLog};
use campfire_store::{DurableFile, InputFile};
use campfire_threads::{Exchange, Job, Unanswered};

use crate::client::report_dir::ReportDir;
use crate::error::ReportWriteError;
use crate::server::report_thread::error::ReportPublishError;
use crate::server::server_layout::ServerLayout;
use crate::server::session_dir::{Bound, JournalBound, SessionDir};

pub(crate) mod error;

/// The thread that writes a local server's reports' logs off the frame, as the frame waits for
/// no disk (02-engine-core.md, Every thread is a job of one list): one report on the thread at a
/// time, at most `QUEUE` waiting behind it in order, and one past them refused.
#[derive(Debug)]
pub(crate) struct ReportThread {
    /// A job's slot is empty only as the exchange keeps it between jobs.
    exchange: Exchange<Option<ReportJob>, ReportDone>,
    queued: VecDeque<ReportJob>,
}

/// A report's log to write: the report's folder, and the log it holds.
#[derive(Debug)]
pub(crate) struct ReportJob {
    pub(crate) dir: ReportDir,
    pub(crate) log: ReportLog,
}

/// The log a report holds: the live session's so far, or the published log a replay replays.
#[derive(Debug)]
pub(crate) enum ReportLog {
    /// The journal of `session` under `layout`, up to `bytes` of its file, of the shape `shape`
    /// there, with the server seed `revealed` of its last segment, as `SessionDir::publish_into`
    /// writes it.
    Journal {
        layout: ServerLayout,
        session: SessionId,
        shape: JournalShape,
        bytes: u64,
        revealed: ServerSeed,
    },
    /// The published log at `source`, copied as it is, as the replay replays the log it decoded
    /// from it and a log's encoding is canonical.
    Replayed { source: PathBuf },
}

/// A report's job, its log written or why not.
#[derive(Debug)]
pub(crate) struct ReportDone {
    pub(crate) job: ReportJob,
    pub(crate) result: Result<(), ReportPublishError>,
}

impl ReportThread {
    /// The most reports that wait behind the one on the thread: a report is a player's chord,
    /// so a few wait at most, and 8 hold a burst of every player of a full session.
    pub(crate) const QUEUE: usize = 8;

    /// Starts the thread.
    pub(crate) fn start() -> Self {
        Self {
            exchange: Exchange::start(Job::Reports, ReportJob::write),
            queued: VecDeque::with_capacity(Self::QUEUE),
        }
    }

    /// Sends `job` to the thread, or queues it behind the one there; refuses it when `QUEUE`
    /// wait, as the frame waits for no disk, and gives back its folder.
    pub(crate) fn send(&mut self, job: ReportJob) -> Result<(), ReportDir> {
        if !self.exchange.is_pending() {
            debug_assert!(
                self.queued.is_empty(),
                "a queued report waits for one on the thread"
            );
            self.exchange.send(|slot| *slot = Some(job));
            return Ok(());
        }
        if self.queued.len() == Self::QUEUE {
            return Err(job.dir);
        }
        self.queued.push_back(job);
        Ok(())
    }

    /// The report on the thread, once it is written; the next queued one then goes.
    pub(crate) fn take(&mut self) -> Option<ReportDone> {
        let done = self.exchange.take()?;
        self.send_queued();
        Some(done)
    }

    /// Waits `wait` at most, in all, for the report on the thread and each queued behind it, and
    /// gives `record` each, in order; an error when one was not written in time: the thread is
    /// then left inside its write, and its drop joins nothing (02-engine-core.md, An exit waits
    /// two seconds for a disk).
    pub(crate) fn settle(
        &mut self,
        wait: Duration,
        mut record: impl FnMut(ReportDone),
    ) -> Result<(), Unanswered> {
        let deadline = Instant::now() + wait;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.exchange.wait_within(left) {
                Ok(None) => return Ok(()),
                Ok(Some(done)) => {
                    self.send_queued();
                    record(done);
                }
                Err(Unanswered { .. }) => {
                    self.exchange.leave();
                    return Err(Unanswered { waited: wait });
                }
            }
        }
    }

    fn send_queued(&mut self) {
        if let Some(next) = self.queued.pop_front() {
            self.exchange.send(|slot| *slot = Some(next));
        }
    }
}

impl ReportJob {
    /// Writes the job's log durably into its folder, made first when missing, on the thread.
    fn write(slot: &mut Option<Self>) -> ReportDone {
        let job = slot.take().expect("a sent job holds its report");
        let result = (job.dir.create())
            .map_err(ReportPublishError::from)
            .and_then(|()| job.log.write(&job.dir.log()));
        ReportDone { job, result }
    }
}

impl ReportLog {
    /// Writes the log durably into `file`, streamed, so a session's log is never whole in memory
    /// (08-sessions.md, A published log is written from the journal).
    fn write(&self, file: &Path) -> Result<(), ReportPublishError> {
        match self {
            Self::Journal {
                layout,
                session,
                shape,
                bytes,
                revealed,
            } => {
                let journal = JournalBound {
                    shape,
                    bound: Bound::Bytes(*bytes),
                };
                SessionDir::publish_into(layout, *session, journal, revealed, file)?;
            }
            Self::Replayed { source } => {
                // The source closes before the copy takes its name, as a system may refuse to
                // replace a file open to read, should the two be one.
                let mut read = Some(InputFile::stream(source, SessionLog::MAX_FILE_LEN)?);
                let mut copy = |into: &mut dyn Write| {
                    let mut read = read.take().expect("a durable write fills its file once");
                    io::copy(&mut read, into).map(drop)
                };
                DurableFile::write_with(file, &mut copy).map_err(ReportWriteError::from)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
