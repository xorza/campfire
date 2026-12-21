use std::collections::VecDeque;
use std::num::NonZeroUsize;
use std::sync::{Arc, Condvar};
use std::time::{Duration, Instant};

use crate::thread_name::ThreadName;
use crate::worker::Worker;
use crate::worker_lock::WorkerLock;

/// A worker that writes the newest values it is given, in order, at most `keeps` of them waiting:
/// one given past them drops the oldest not yet written, so a slow disk or relay skips values and
/// never queues more, and no caller waits for it. A failed write stops nothing, as each write is
/// whole and the next value follows the one that failed: the newest failure is kept for the
/// holder to take once, through `take_failure` or `close`, in place of one not taken yet, as a
/// newer value replaces an older one. Closing or dropping the writer writes the values it holds,
/// then ends the worker; it waits for that as long as its `CloseWait` says, then keeps that wait's
/// failure and leaves the worker inside its write, so a disk that never answers does not hold its
/// holder's exit (02-engine-core.md, An exit waits two seconds for a disk).
#[derive(Debug)]
pub struct LatestWriter<T, E> {
    shared: Arc<LatestShared<T, E>>,
    close: CloseWait<E>,
    /// Dropped after the writer's `Drop` closes it, or leaves it.
    worker: Worker,
}

/// How long a writer's close waits for its worker, `wait`, and the failure it keeps of a value
/// its worker has not written by then, `unwritten` of the wait.
#[derive(Debug, Clone, Copy)]
pub struct CloseWait<E> {
    pub wait: Duration,
    pub unwritten: fn(Duration) -> E,
}

/// How a writer holds what it has not written: the most values it keeps waiting, one for a
/// writer of the newest alone, and how its close waits.
#[derive(Debug, Clone, Copy)]
pub struct WriterKeeps<E> {
    pub most: NonZeroUsize,
    pub close: CloseWait<E>,
}

/// What the caller and the worker share.
#[derive(Debug)]
struct LatestShared<T, E> {
    latest: WorkerLock<Latest<T, E>>,
    wake: Condvar,
    /// Notified as the worker ends a write.
    written: Condvar,
}

#[derive(Debug)]
struct Latest<T, E> {
    /// The newest values the worker has not taken yet, the oldest first, at most `most`.
    pending: VecDeque<T>,
    most: NonZeroUsize,
    /// The newest failure the holder has not taken yet.
    failure: Option<E>,
    /// Whether the worker writes a value it took.
    writing: bool,
    closing: bool,
    /// The values a newer one dropped before the worker took them (02-engine-core.md, A worker
    /// counts what it skipped and what it held back).
    skipped: u64,
}

impl<T: Send + 'static, E: Send + 'static> LatestWriter<T, E> {
    /// Starts the worker `name`, which writes each value with `write`, holding them as `keeps`
    /// says.
    pub fn start(
        name: impl Into<ThreadName>,
        mut write: impl FnMut(&T) -> Result<(), E> + Send + 'static,
        keeps: WriterKeeps<E>,
    ) -> Self {
        let WriterKeeps { most, close } = keeps;
        let shared = Arc::new(LatestShared {
            latest: WorkerLock::new(Latest {
                pending: VecDeque::with_capacity(most.get()),
                most,
                failure: None,
                writing: false,
                closing: false,
                skipped: 0,
            }),
            wake: Condvar::new(),
            written: Condvar::new(),
        });
        let writing = Arc::clone(&shared);
        let worker = Worker::start(name, move || {
            loop {
                let mut latest = writing.latest.lock();
                while latest.pending.is_empty() && !latest.closing {
                    latest = writing.latest.wait(&writing.wake, latest);
                }
                let Some(value) = latest.pending.pop_front() else {
                    return;
                };
                latest.writing = true;
                drop(latest);
                let written = write(&value);
                let mut latest = writing.latest.lock();
                latest.writing = false;
                if let Err(error) = written {
                    latest.failure = Some(error);
                }
                drop(latest);
                writing.written.notify_all();
            }
        });
        Self {
            shared,
            close,
            worker,
        }
    }

    /// Hands `value` to the worker, after those it has not taken yet; past the most it keeps,
    /// in place of the oldest, which it counts as skipped.
    pub fn give(&self, value: T) {
        let mut latest = self.shared.latest.lock();
        if latest.pending.len() == latest.most.get() {
            latest.pending.pop_front();
            latest.skipped += 1;
        }
        latest.pending.push_back(value);
        drop(latest);
        self.shared.wake.notify_one();
    }

    /// The values skipped since the writer started.
    pub fn skipped(&self) -> u64 {
        self.shared.latest.lock().skipped
    }

    /// The newest write that failed since the last call, if one did.
    pub fn take_failure(&self) -> Option<E> {
        self.shared.latest.lock().failure.take()
    }

    /// Closes each of `writers`, as its drop does, within one wait, the longest of their closes':
    /// each is told to close before any is waited for, so writers whose workers each wait on a
    /// peer of their own end in the time of the slowest, not in the sum of theirs.
    pub fn close_all(writers: Vec<Self>) {
        for writer in &writers {
            writer.start_close();
        }
        let start = Instant::now();
        for mut writer in writers {
            let until = start + writer.close.wait;
            writer.finish_close(until);
        }
    }

    /// Closes the writer, as a drop does, once the worker wrote the values it held or the close's
    /// wait passed; the newest failure no `take_failure` took, if one, the wait's for a value
    /// left unwritten.
    pub fn close(self) -> Option<E> {
        let shared = Arc::clone(&self.shared);
        drop(self);
        shared.latest.lock().failure.take()
    }
}

/// Closes the writer: the worker writes the values it holds, then ends, and the writer's worker
/// joins it as it drops after this; a worker that has not written them once the close's wait
/// passed is left, the values dropped and the wait's failure kept.
impl<T, E> Drop for LatestWriter<T, E> {
    fn drop(&mut self) {
        self.start_close();
        let until = Instant::now() + self.close.wait;
        self.finish_close(until);
    }
}

impl<T, E> LatestWriter<T, E> {
    /// Tells the worker to write the values it holds, then end.
    fn start_close(&self) {
        let shared = &self.shared;
        shared.latest.lock_to_close().closing = true;
        shared.wake.notify_one();
    }

    /// Waits until the worker that was told to close wrote the values it held, or `until`
    /// passes, then leaves it inside its write, the values dropped and the wait's failure kept; at
    /// once for a worker it left already, or that wrote them.
    fn finish_close(&mut self, until: Instant) {
        if !self.worker.joins() {
            return;
        }
        let shared = &self.shared;
        let CloseWait { wait, unwritten } = self.close;
        let written = |latest: &Latest<T, E>| latest.pending.is_empty() && !latest.writing;
        let left = until.saturating_duration_since(Instant::now());
        let mut latest = shared.latest.wait_to_close(&shared.written, left, written);
        if written(&latest) {
            return;
        }
        latest.pending.clear();
        latest.failure = Some(unwritten(wait));
        drop(latest);
        self.worker.leave();
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use core::time::Duration;

    use crate::latest_writer::LatestWriter;

    impl<T, E> LatestWriter<T, E> {
        /// Waits until the worker wrote each value it was given, or `timeout` passes; whether it
        /// did. A test that reads what the writer wrote waits here, not in a loop of sleeps.
        pub fn wait_settled(&self, timeout: Duration) -> bool {
            let shared = &self.shared;
            shared.latest.wait_for(&shared.written, timeout, |latest| {
                latest.pending.is_empty() && !latest.writing
            })
        }
    }
}

#[cfg(test)]
mod tests;
