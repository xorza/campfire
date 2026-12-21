use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use campfire_store::EXIT_WAIT;
use campfire_threads::{Job, JoinOutcome, Worker, WorkerWatch};

/// The thread of a server that a client's process runs, with the word that stops it: its holder
/// asks it to stop and waits a bound for its exit, in a `stop` or as it drops, so a disk that
/// does not answer the server holds neither a player's closed window nor a drop.
#[derive(Debug)]
pub(crate) struct ServerThread {
    stop: Arc<AtomicBool>,
    worker: Worker,
}

impl ServerThread {
    /// The longest a stop waits for the server's exit, which waits for its disk three times,
    /// `EXIT_WAIT` each: for its last snapshot, its journal and its published log
    /// (02-engine-core.md, An exit waits two seconds for a disk).
    const STOP_WAIT: Duration = EXIT_WAIT.saturating_mul(3);

    /// Starts the thread of `job`, which runs `run`, a server's app that exits once `stop` is
    /// set.
    pub(crate) fn start(
        job: Job,
        stop: Arc<AtomicBool>,
        run: impl FnOnce() + Send + 'static,
    ) -> Self {
        Self {
            stop,
            worker: Worker::start(job, run),
        }
    }

    /// A watch of the thread's end, which the server's client reads as it plays.
    pub(crate) fn watch(&self) -> WorkerWatch {
        self.worker.watch()
    }

    /// Asks the server to stop, and waits `STOP_WAIT` at most for its thread: joined, it wrote
    /// what its exit writes; left, it is still at its exit, and ends with the process.
    pub(crate) fn stop(mut self) -> JoinOutcome {
        self.close()
    }

    fn close(&mut self) -> JoinOutcome {
        self.stop.store(true, Ordering::Relaxed);
        self.worker.join_within(Self::STOP_WAIT)
    }
}

impl Drop for ServerThread {
    fn drop(&mut self) {
        // A thread that `stop` joined or left, or that a panic's unwinding drops, is joined no
        // more; any other stops as it does at a `stop`, whose outcome nobody reads.
        if self.worker.joins() {
            self.close();
        } else {
            self.stop.store(true, Ordering::Relaxed);
        }
    }
}
