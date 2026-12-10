use std::sync::{Mutex, MutexGuard};

use campfire_console::{FailedScriptCall, ScriptFailureCount};
use campfire_log::LogRecord;
use campfire_runner::ScriptCallFailed;
use campfire_sim::StableId;

/// What the log's tap saw that a console reads: the script calls that failed since the console
/// opened, and whether an event of the message a run waits for came since it started to wait.
/// The tap's taker, on each thread that logs, and the consoles that read it share it, so it
/// holds its own lock, and holds it over nothing that panics or logs
/// (02-engine-core.md, What the tap saw locks itself).
#[derive(Debug, Default)]
pub struct LogSeen(Mutex<Seen>);

#[derive(Debug, Default)]
struct Seen {
    failures: ScriptFailureCount,
    watch: Option<EventWatch>,
}

/// The message a run waits for, and whether an event of it came.
#[derive(Debug)]
struct EventWatch {
    message: String,
    seen: bool,
}

impl LogSeen {
    /// Takes the log's `record`: a failed script call it counts, and an event of the message it
    /// waits for. The record is read before the lock is taken.
    pub fn see(&self, record: &LogRecord) {
        let failed = record.read::<ScriptCallFailed>().ok().flatten();
        let failed = failed.map(|failed| FailedScriptCall {
            tick: failed.tick.get(),
            unit: failed.unit.map(StableId::get),
            hook: failed.hook,
            error: failed.error,
        });
        let message = record.text("message");
        let mut seen = self.lock();
        if let Some(failed) = failed {
            seen.failures.note(failed);
        }
        if let Some(watch) = &mut seen.watch
            && message == Some(watch.message.as_str())
        {
            watch.seen = true;
        }
    }

    /// The count of the script calls that failed, and the latest.
    pub fn failures(&self) -> ScriptFailureCount {
        self.lock().failures.clone()
    }

    /// The count of `failures` alone, which a run reads each tick, with no copy of the latest.
    pub fn failure_count(&self) -> u64 {
        self.lock().failures.count
    }

    /// Waits for an event of `message`, from now on.
    pub fn watch(&self, message: String) {
        self.lock().watch = Some(EventWatch {
            message,
            seen: false,
        });
    }

    /// Waits for no event.
    pub fn unwatch(&self) {
        self.lock().watch = None;
    }

    /// Whether an event of the message it waits for came.
    pub fn is_watched_seen(&self) -> bool {
        (self.lock().watch.as_ref()).is_some_and(|watch| watch.seen)
    }

    fn lock(&self) -> MutexGuard<'_, Seen> {
        (self.0.lock()).expect("no code panics holding what the log's tap saw")
    }
}

#[cfg(test)]
mod tests;
