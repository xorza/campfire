use std::fs::OpenOptions;
use std::mem;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar};
use std::time::{Duration, Instant};

use campfire_threads::{ThreadName, Worker, WorkerLock};
use campfire_vitals::{Counter, Histogram, Peak};

use crate::append_writer::append_file::AppendFile;
use crate::append_writer::append_watch::AppendWatch;
use crate::append_writer::error::{AppendError, AppendOpenError};
use crate::append_writer::slow_sync::SlowSync;
use crate::durable_file::DurableFile;
use crate::exit_wait::EXIT_WAIT;
use crate::path_error::PathError;

pub(crate) mod append_file;
pub(crate) mod append_watch;
pub(crate) mod error;
pub(crate) mod slow_sync;

/// A file that records are appended to, as a write-ahead journal's: the caller puts each record
/// into a buffer, never touching the disk, and a worker appends what the buffer holds, syncs, and
/// publishes how many records are durable; the next sync waits for the next records, so a burst
/// of records shares one sync. A crash loses at most the records not yet synced. A failed write
/// or sync is never retried, as the data a failed sync held may be lost and a retry can succeed
/// over the loss: the worker stops, and keeps the failure for its holder to take once, through
/// the writer's watch or its `close`. A sync slower than `SLOW_SYNC` is kept for the caller to
/// see. The writer fails, as a failed sync does, when a write and its sync run past `HUNG_SYNC`
/// as the watch sees it, or when the caller's records the worker has not taken pass
/// `MAX_BEHIND`, so a disk that stops or falls behind ends the writer rather than grows its
/// memory without a bound. Closing or dropping the writer writes and syncs what it holds, then
/// ends the worker, and waits `EXIT_WAIT` for it at most. A worker still inside a write then,
/// or as a stopped writer closes, is left there, and a writer nothing stopped before stops at
/// `Unsynced`: it keeps no record more and nothing reads what that write gives, so a disk that
/// never answers does not hold its holder's exit (02-engine-core.md, Every thread is a job of
/// one list; 02-engine-core.md, An exit waits two seconds for a disk).
#[derive(Debug)]
pub struct AppendWriter {
    shared: Arc<AppendShared>,
    /// Dropped after the writer's `Drop` closes it, or leaves it.
    worker: Worker,
}

/// What the caller and the worker share.
#[derive(Debug)]
struct AppendShared {
    state: WorkerLock<AppendState>,
    /// The worker waits on it for records or for the close.
    wake: Condvar,
    /// Notified as the writer syncs records or stops.
    settled: Condvar,
    /// The records synced: written under `state`'s lock, and read without it by a watch that
    /// asks each frame.
    durable: AtomicU64,
    bounds: AppendBounds,
}

/// The bounds a writer keeps: `AppendWriter::BOUNDS`, or shorter ones under test.
#[derive(Debug, Clone, Copy)]
struct AppendBounds {
    /// A sync longer than this is slow.
    slow_after: Duration,
    /// A write and its sync that run longer than this are hung.
    hung_after: Duration,
    /// The most bytes of records the worker has not taken.
    max_behind: usize,
    /// The longest its close waits for the worker.
    close_wait: Duration,
}

/// All that the caller and the worker both write, under one lock, so no order of locks is to
/// keep.
#[derive(Debug)]
struct AppendState {
    /// The records the caller appended and the worker has not taken yet.
    bytes: Vec<u8>,
    /// The records appended since the start, taken or not.
    records: Counter,
    /// Their bytes.
    appended_bytes: Counter,
    /// The time of each sync the worker made.
    syncs_ns: Histogram,
    /// The bytes the worker had not taken, against `max_behind` (02-engine-core.md, Each writer
    /// counts what it writes).
    behind: Peak,
    closing: bool,
    /// The writer stopped at a failure, so no record is kept any more.
    stopped: bool,
    /// The failure it stopped at, until its holder takes it.
    failure: Option<AppendError>,
    /// The slowest sync since the last one its holder took.
    slow: Option<SlowSync>,
    /// When the write and the sync that run now began.
    running: Option<Instant>,
}

impl AppendWriter {
    /// How long a sync takes before it is slow, as etcd warns of a slow `fdatasync`: a sync of
    /// a few records takes milliseconds on a healthy disk, and a second is far past what a
    /// burst of them costs.
    pub const SLOW_SYNC: Duration = Duration::from_secs(1);

    /// How long a write and its sync run before they are hung: two minutes, as long as Linux's
    /// hung task detector lets a task wait on the disk before it reports it.
    pub const HUNG_SYNC: Duration = Duration::from_secs(120);

    /// The most bytes of records the worker has not taken: 64 MiB, minutes of a busy match's
    /// journal at tens of kilobytes a second, so only a disk far behind its writer comes to it.
    pub const MAX_BEHIND: usize = 64 << 20;

    const BOUNDS: AppendBounds = AppendBounds {
        slow_after: Self::SLOW_SYNC,
        hung_after: Self::HUNG_SYNC,
        max_behind: Self::MAX_BEHIND,
        close_wait: EXIT_WAIT,
    };

    /// A new file at `path`, holding `head` alone, written durably as a whole file, and open to
    /// append on the worker `name`.
    pub fn create(
        name: impl Into<ThreadName>,
        path: &Path,
        head: &[u8],
    ) -> Result<Self, PathError<AppendOpenError>> {
        let open = || {
            DurableFile::write_case(path, head).map_err(AppendOpenError::Create)?;
            OpenOptions::new()
                .append(true)
                .open(path)
                .map_err(AppendOpenError::Open)
        };
        let file = open().map_err(PathError::at(path))?;
        Ok(Self::start(name.into(), file))
    }

    /// The file at `path`, cut to its first `whole` bytes, those a read found whole, so a torn
    /// tail is gone before the next record, and open to append on the worker `name`.
    pub fn reopen(
        name: impl Into<ThreadName>,
        path: &Path,
        whole: u64,
    ) -> Result<Self, PathError<AppendOpenError>> {
        let open = || {
            let file = OpenOptions::new()
                .write(true)
                .open(path)
                .map_err(AppendOpenError::Open)?;
            file.set_len(whole).map_err(AppendOpenError::Cut)?;
            file.sync_all().map_err(AppendOpenError::Cut)?;
            drop(file);
            OpenOptions::new()
                .append(true)
                .open(path)
                .map_err(AppendOpenError::Open)
        };
        let file = open().map_err(PathError::at(path))?;
        Ok(Self::start(name.into(), file))
    }

    /// A writer that appends to `file` on the worker `name`.
    fn start<F: AppendFile>(name: ThreadName, file: F) -> Self {
        Self::start_bounded(name, file, Self::BOUNDS)
    }

    /// A writer that keeps `bounds`.
    fn start_bounded<F: AppendFile>(name: ThreadName, file: F, bounds: AppendBounds) -> Self {
        let max_behind = u64::try_from(bounds.max_behind).expect("a bound fits 64 bits");
        let state = AppendState {
            bytes: Vec::new(),
            records: Counter::default(),
            appended_bytes: Counter::default(),
            syncs_ns: Histogram::default(),
            behind: Peak::new(max_behind),
            closing: false,
            stopped: false,
            failure: None,
            slow: None,
            running: None,
        };
        let shared = Arc::new(AppendShared {
            state: WorkerLock::new(state),
            wake: Condvar::new(),
            settled: Condvar::new(),
            durable: AtomicU64::new(0),
            bounds,
        });
        let writing = Arc::clone(&shared);
        let worker = Worker::start(name, move || writing.write(file));
        Self { shared, worker }
    }

    /// Appends the `records` records `write` puts in the buffer it is given, at its end, for the
    /// worker, which one wake hands it; nothing once the worker stopped at a failure. Records that
    /// take the buffer past `MAX_BEHIND` stop the writer.
    pub fn append(&self, records: u64, write: impl FnOnce(&mut Vec<u8>)) {
        let mut state = self.shared.state.lock();
        if state.stopped {
            return;
        }
        let before = state.bytes.len();
        write(&mut state.bytes);
        let bytes = state.bytes.len();
        state.records.add(records);
        (state.appended_bytes).add(u64::try_from(bytes - before).expect("bytes fit 64 bits"));
        state
            .behind
            .record(u64::try_from(bytes).expect("bytes fit 64 bits"));
        if bytes > self.shared.bounds.max_behind {
            self.shared.stop(&mut state, AppendError::Behind { bytes });
            return;
        }
        drop(state);
        self.shared.wake.notify_one();
    }

    pub fn watch(&self) -> AppendWatch {
        AppendWatch(Arc::clone(&self.shared))
    }

    /// Closes the writer, as a drop does, once the worker wrote and synced what it held or the
    /// close's wait passed; the failure that stopped it, if one did and no `take_failure` took
    /// it.
    pub fn close(self) -> Option<AppendError> {
        let shared = Arc::clone(&self.shared);
        drop(self);
        shared.state.lock().failure.take()
    }
}

impl AppendShared {
    /// The worker: takes what the caller appended, writes and syncs it, until the writer closes
    /// or a write or a sync fails.
    fn write<F: AppendFile>(&self, mut file: F) {
        let mut taken = Vec::new();
        loop {
            let mut state = self.state.lock();
            while state.bytes.is_empty() && !state.closing {
                state = self.state.wait(&self.wake, state);
            }
            if state.bytes.is_empty() {
                return;
            }
            mem::swap(&mut state.bytes, &mut taken);
            let records = state.records.total();
            state.running = Some(Instant::now());
            drop(state);
            let mut took = None;
            let written = file
                .append(&taken)
                .map_err(AppendError::Write)
                .and_then(|()| {
                    let start = Instant::now();
                    let synced = file.sync().map_err(AppendError::Sync);
                    took = Some(start.elapsed());
                    synced
                });
            let mut state = self.state.lock();
            state.running = None;
            if let Some(took) = took {
                self.note_sync(&mut state, took);
            }
            if let Err(error) = written {
                self.stop(&mut state, error);
                // Stopped, it waits for its writer to close, so its worker ends only then, as
                // `Worker::check` holds every worker to.
                while !state.closing {
                    state = self.state.wait(&self.wake, state);
                }
                return;
            }
            self.durable.store(records, Ordering::Release);
            drop(state);
            self.settled.notify_all();
            taken.clear();
        }
    }

    /// Stops the writer at `error`, with `state` held, unless it stopped at a failure before: it
    /// keeps no record more, and keeps the failure for its holder, under the lock a holder that
    /// sees the writer settled takes to find it.
    fn stop(&self, state: &mut AppendState, error: AppendError) {
        if state.stopped {
            return;
        }
        state.stopped = true;
        state.bytes = Vec::new();
        state.failure = Some(error);
        self.settled.notify_all();
    }

    /// Stops the writer when the write and the sync that run at `now` have run past
    /// `hung_after`, then gives the failure that stopped the writer, the first time it is asked
    /// after it. The time is the caller's, so a test states the instant a sync is hung at.
    fn take_failure(&self, now: Instant) -> Option<AppendError> {
        let mut state = self.state.lock();
        if let Some(since) = state.running {
            let running = now.saturating_duration_since(since);
            if running > self.bounds.hung_after {
                self.stop(&mut state, AppendError::Hung { running });
            }
        }
        state.failure.take()
    }

    /// Records a sync that took `took`, and keeps it when it is slow, and slower than one kept.
    fn note_sync(&self, state: &mut AppendState, took: Duration) {
        (state.syncs_ns).record(u64::try_from(took.as_nanos()).unwrap_or(u64::MAX));
        if took <= self.bounds.slow_after {
            return;
        }
        if state.slow.is_none_or(|kept| kept.took < took) {
            state.slow = Some(SlowSync { took });
        }
    }
}

/// Closes the writer: the worker writes and syncs what it holds, then ends, and the writer's
/// worker joins it as it drops after this. A writer whose worker is inside a write once the
/// writer stopped, or once the close's wait passed, which stops it at `Unsynced`, leaves the
/// worker instead: the write may never return, and its result goes nowhere.
impl Drop for AppendWriter {
    fn drop(&mut self) {
        let shared = &self.shared;
        let mut state = shared.state.lock_to_close();
        state.closing = true;
        drop(state);
        shared.wake.notify_one();
        if !self.worker.joins() {
            return;
        }
        // A stopped writer holds no bytes, so its wait ends at once.
        let waited = shared.bounds.close_wait;
        let synced = |state: &AppendState| state.running.is_none() && state.bytes.is_empty();
        let ended = |state: &AppendState| state.stopped || synced(state);
        let mut state = shared.state.wait_to_close(&shared.settled, waited, ended);
        if synced(&state) {
            return;
        }
        shared.stop(&mut state, AppendError::Unsynced { waited });
        drop(state);
        self.worker.leave();
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::io;

    use campfire_threads::ThreadName;

    use crate::append_writer::AppendWriter;
    use crate::append_writer::append_file::AppendFile;

    /// A file whose appends take and whose every sync fails.
    #[derive(Debug)]
    struct FailingSync;

    impl AppendFile for FailingSync {
        fn append(&mut self, _: &[u8]) -> io::Result<()> {
            Ok(())
        }

        fn sync(&mut self) -> io::Result<()> {
            Err(io::Error::other("sync failed"))
        }
    }

    impl AppendWriter {
        /// A writer on the worker `name` whose every sync fails, as a full or a failing disk's.
        pub fn failing_sync(name: impl Into<ThreadName>) -> Self {
            Self::start(name.into(), FailingSync)
        }
    }
}

#[cfg(test)]
mod tests;
