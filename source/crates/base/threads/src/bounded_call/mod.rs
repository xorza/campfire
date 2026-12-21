use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use crate::thread_name::ThreadName;
use crate::unanswered::Unanswered;
use crate::worker::Worker;

/// One call on a thread of its own, whose caller waits a bound for its answer, as an exit does
/// for a write to a disk that may never answer (02-engine-core.md, An exit waits two seconds for
/// a disk). A call that panicked passes its panic on to the wait.
#[derive(Debug)]
pub struct BoundedCall<T> {
    answer: Receiver<T>,
    worker: Worker,
}

impl<T: Send + 'static> BoundedCall<T> {
    /// Starts the thread `name`, which runs `call`.
    pub fn start(name: impl Into<ThreadName>, call: impl FnOnce() -> T + Send + 'static) -> Self {
        // One slot, so the thread never waits for its caller to take the answer.
        let (sent, answer) = mpsc::sync_channel(1);
        let worker = Worker::start(name, move || {
            // A caller that gave up dropped its end, and the answer goes nowhere.
            let _ = sent.send(call());
        });
        Self { answer, worker }
    }

    /// The call's answer, waiting `wait` at most for it; with none in time, the thread is left
    /// inside its call, to end with it or with the process.
    pub fn wait_within(mut self, wait: Duration) -> Result<T, Unanswered> {
        match self.answer.recv_timeout(wait) {
            Ok(answer) => Ok(answer),
            Err(RecvTimeoutError::Timeout) => {
                self.worker.leave();
                Err(Unanswered { waited: wait })
            }
            Err(RecvTimeoutError::Disconnected) => self.worker.resume_panic(),
        }
    }
}

#[cfg(test)]
mod tests;
