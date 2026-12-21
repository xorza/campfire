use std::panic;
use std::sync::{Arc, Condvar};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::thread_name::ThreadName;
use crate::worker_lock::WorkerLock;

/// A named thread that runs one job until its holder ends it. The holder's `Drop` tells the job to
/// close, through the job's own wake: a flag and a condition variable, or a channel it drops.
/// The worker, a field of the holder, drops after that and joins the thread, and a panic of the
/// thread passes on to the holder. Dropped while its own thread unwinds a panic, it does not
/// join: a crash then ends the process at once, as a worker blocked on a disk that does not
/// answer would hold it, and what the worker had not synced is lost, as a crash loses it; nor
/// does it pass the worker's panic on, which would abort. A holder that gave up on what its
/// thread waits for leaves it, and its drop joins nothing; one that waits a bound for its thread
/// joins it within that, or leaves it (02-engine-core.md, Every thread is a job of one list).
#[derive(Debug)]
pub struct Worker {
    thread: Option<JoinHandle<()>>,
    end: WorkerEnd,
    thread_end: Arc<ThreadEnd>,
}

/// Whether a worker's thread came to the end of its job, by a return or by a panic: what the
/// thread raises as it ends, and a bounded join and each watch wait on or read.
#[derive(Debug, Default)]
struct ThreadEnd {
    ended: WorkerLock<bool>,
    raised: Condvar,
}

impl ThreadEnd {
    /// An end not raised yet. Where the OS has no futex, as on macOS, std boxes a mutex and a
    /// condition variable at their first use: the start uses both once, so the thread's end
    /// allocates nothing on the thread, whose job an allocation audit counts alone.
    fn new() -> Self {
        let end = Self::default();
        drop(end.ended.lock());
        end.raised.notify_all();
        end
    }
}

/// Raises a worker's end as its job returns or unwinds.
struct RaiseEnded(Arc<ThreadEnd>);

impl Drop for RaiseEnded {
    fn drop(&mut self) {
        *self.0.ended.lock_to_close() = true;
        self.0.raised.notify_all();
    }
}

/// How a bounded join ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinOutcome {
    /// The thread ended within the wait, and was joined.
    Joined,
    /// The thread was still at its job, and is left to the process's exit.
    Left,
}

/// Whether a worker's thread ended, for a holder that is not the worker's: std's
/// `JoinHandle::is_finished` answers the handle's holder alone.
#[derive(Debug, Clone)]
pub struct WorkerWatch(Arc<ThreadEnd>);

impl WorkerWatch {
    /// Whether the thread came to the end of its job, by a return or by a panic.
    pub fn ended(&self) -> bool {
        *self.0.ended.lock()
    }
}

/// What a worker's drop does with its thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkerEnd {
    /// Joins it, once its holder told its job to close.
    Joined,
    /// Leaves it to the process's exit, as no holder can wake its wait, or as its holder gave
    /// up on the wait.
    Left,
}

impl Worker {
    /// Starts the thread `name`, a job's, which runs `run`.
    pub fn start(name: impl Into<ThreadName>, run: impl FnOnce() + Send + 'static) -> Self {
        Self::spawn(name.into(), Box::new(run), WorkerEnd::Joined)
    }

    /// Starts the thread `name`, a job's, which runs `run`, a wait that no holder can wake, as a
    /// read of the standard input, which no OS wakes portably: its drop leaves the thread blocked,
    /// to end with the process (02-engine-core.md, A reader of the standard input is left to the
    /// exit).
    pub fn start_left(name: impl Into<ThreadName>, run: impl FnOnce() + Send + 'static) -> Self {
        Self::spawn(name.into(), Box::new(run), WorkerEnd::Left)
    }

    fn spawn(name: ThreadName, run: Box<dyn FnOnce() + Send>, end: WorkerEnd) -> Self {
        let thread_end = Arc::new(ThreadEnd::new());
        let raise = RaiseEnded(Arc::clone(&thread_end));
        let thread = thread::Builder::new()
            .name(name.as_str().to_owned())
            .spawn(move || {
                let _raise = raise;
                run();
            })
            .expect("the OS starts a thread");
        Self {
            thread: Some(thread),
            end,
            thread_end,
        }
    }

    /// A watch of the thread's end, for a holder that is not the worker's.
    pub fn watch(&self) -> WorkerWatch {
        WorkerWatch(Arc::clone(&self.thread_end))
    }

    /// Waits `wait` at most for the thread to come to the end of its job, which its holder told
    /// to close: joins it then, passing its panic on, or leaves it, as `leave` does.
    pub fn join_within(&mut self, wait: Duration) -> JoinOutcome {
        let ThreadEnd { ended, raised } = &*self.thread_end;
        if !ended.wait_for(raised, wait, |ended| *ended) {
            self.leave();
            return JoinOutcome::Left;
        }
        let thread = self.thread.take().expect("a worker joins once");
        if let Err(payload) = thread.join() {
            panic::resume_unwind(payload);
        }
        JoinOutcome::Joined
    }

    /// Lets the thread go with no join at the drop: its holder gave up on what the thread waits
    /// for, as a write to a disk that stopped answering, and reads nothing the thread still
    /// writes.
    pub const fn leave(&mut self) {
        self.end = WorkerEnd::Left;
    }

    /// Whether its drop joins its thread, which no join took yet: a holder that waits no longer
    /// than a bound for the join asks before it waits, and leaves a thread that did not come to
    /// its end in time.
    pub fn joins(&self) -> bool {
        self.thread.is_some() && self.end == WorkerEnd::Joined && !thread::panicking()
    }

    /// Passes on the panic of the thread when it ended while its holder still needs it, as a
    /// worker ends early only by a panic; nothing while it runs. A holder whose job's channel
    /// cannot tell it the thread ended calls it where it next needs the worker.
    pub fn check(&mut self) {
        if self.thread.as_ref().is_some_and(JoinHandle::is_finished) {
            self.resume_panic();
        }
    }

    /// Joins the thread, which ended while its holder still needed it, or which ends as it
    /// unwinds, and passes its panic on: a worker ends early only by a panic.
    pub fn resume_panic(&mut self) -> ! {
        let thread = self.thread.take().expect("a worker joins once");
        match thread.join() {
            Err(payload) => panic::resume_unwind(payload),
            Ok(()) => panic!("a worker ends only as its holder closes it, or by a panic"),
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        if !self.joins() {
            return;
        }
        let thread = self
            .thread
            .take()
            .expect("a worker that joins holds its thread");
        if let Err(payload) = thread.join() {
            panic::resume_unwind(payload);
        }
    }
}

#[cfg(test)]
mod tests;
