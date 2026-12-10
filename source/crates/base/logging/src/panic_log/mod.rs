use std::panic::{self, PanicHookInfo};
use std::thread;
use std::time::Duration;

use campfire_log::LogEvent;
use campfire_store::StreamSender;
use serde::Deserialize;
use tracing::error;

/// A thread panicked: what the process's panic hook logs, so the log file and a console hold why
/// a run ended, which the shipped build's abort would else leave on standard error alone.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Panicked {
    /// The panic's own message; `Box<dyn Any>` for a payload that is no text, as std prints one.
    pub text: String,
    /// The panic's file, line and column, as `Location` writes them; empty where std names none.
    pub at: String,
    /// The thread's name, or its id where it has none.
    pub thread: String,
}

/// The process's panic hook: it logs each panic as `Panicked`, waits for the log file's worker
/// to write what it holds, then runs the hook that stood before it, std's, which prints the
/// panic and its backtrace. A build that aborts on a panic ends right after the hook, so without
/// the wait the file would lose its buffer, the panic's own line with it
/// (02-engine-core.md, A panic is a log event).
#[derive(Debug)]
pub(crate) struct PanicLog;

impl LogEvent for Panicked {
    const MESSAGE: &'static str = "a thread panicked";

    fn log(&self) {
        error!(
            text = self.text.as_str(),
            at = self.at.as_str(),
            thread = self.thread.as_str(),
            "{}",
            Self::MESSAGE
        );
    }
}

impl Panicked {
    fn of(info: &PanicHookInfo<'_>) -> Self {
        let current = thread::current();
        Self {
            text: info.payload_as_str().unwrap_or("Box<dyn Any>").to_owned(),
            at: info
                .location()
                .map_or_else(String::new, ToString::to_string),
            thread: current
                .name()
                .map_or_else(|| format!("{:?}", current.id()), str::to_owned),
        }
    }
}

impl PanicLog {
    /// The longest a panic waits for the log file's worker: far past a write of the buffer to a
    /// disk that answers, and short for a supervisor that waits for the exit code of a process
    /// whose disk does not.
    pub(crate) const DRAIN: Duration = Duration::from_secs(2);

    /// Puts the hook before the one the process holds, with the log `file`'s sender when a file
    /// is written. The hook is the process's one, as std keeps it, so a binary installs it once,
    /// as its log starts.
    pub(crate) fn install(file: Option<StreamSender>) {
        let before = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            Panicked::of(info).log();
            if let Some(file) = &file {
                // Whether the worker wrote all, the panic goes on: a file that stopped is its
                // holder's to report.
                let _ = file.drain(Self::DRAIN);
            }
            before(info);
        }));
    }
}

#[cfg(test)]
mod tests;
