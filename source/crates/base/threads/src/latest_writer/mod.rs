use std::sync::{Arc, Condvar};

use crate::thread_name::ThreadName;
use crate::worker::Worker;
use crate::worker_lock::WorkerLock;

/// A worker that writes the newest value it is given: a value not yet written is replaced by a
/// newer one, so a slow disk skips values and never queues them, and no caller waits for it. A
/// failed write stops nothing, as each write is whole and the next value replaces the one that
/// failed: the newest failure is kept for the holder to take once, through `take_failure` or
/// `close`, in place of one not taken yet, as a newer value replaces an older one. Closing or
/// dropping the writer writes the value it holds, then ends the worker.
#[derive(Debug)]
pub struct LatestWriter<T, E> {
    shared: Arc<LatestShared<T, E>>,
    /// Dropped after the writer's `Drop` closes it.
    _worker: Worker,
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
    /// The newest value the worker has not taken yet.
    newest: Option<T>,
    /// The newest failure the holder has not taken yet.
    failure: Option<E>,
    /// Whether the worker writes a value it took.
    writing: bool,
    closing: bool,
}

impl<T: Send + 'static, E: Send + 'static> LatestWriter<T, E> {
    /// Starts the worker `name`, which writes each value with `write`.
    pub fn start(
        name: impl Into<ThreadName>,
        mut write: impl FnMut(&T) -> Result<(), E> + Send + 'static,
    ) -> Self {
        let shared = Arc::new(LatestShared {
            latest: WorkerLock::new(Latest {
                newest: None,
                failure: None,
                writing: false,
                closing: false,
            }),
            wake: Condvar::new(),
            written: Condvar::new(),
        });
        let writing = Arc::clone(&shared);
        let worker = Worker::start(name, move || {
            loop {
                let mut latest = writing.latest.lock();
                while latest.newest.is_none() && !latest.closing {
                    latest = writing.latest.wait(&writing.wake, latest);
                }
                let Some(value) = latest.newest.take() else {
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
            _worker: worker,
        }
    }

    /// Hands `value` to the worker, in place of one it has not taken yet.
    pub fn give(&self, value: T) {
        self.shared.latest.lock().newest = Some(value);
        self.shared.wake.notify_one();
    }

    /// The newest write that failed since the last call, if one did.
    pub fn take_failure(&self) -> Option<E> {
        self.shared.latest.lock().failure.take()
    }

    /// Closes the writer, as a drop does, once the worker wrote the value it held; the newest
    /// failure no `take_failure` took, if one.
    pub fn close(self) -> Option<E> {
        let shared = Arc::clone(&self.shared);
        drop(self);
        shared.latest.lock().failure.take()
    }
}

impl<T, E> Drop for LatestWriter<T, E> {
    fn drop(&mut self) {
        let mut latest = self.shared.latest.lock_to_close();
        latest.closing = true;
        drop(latest);
        self.shared.wake.notify_one();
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
                latest.newest.is_none() && !latest.writing
            })
        }
    }
}

#[cfg(test)]
mod tests;
