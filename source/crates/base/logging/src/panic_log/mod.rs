use std::panic::{self, PanicHookInfo};
use std::thread;

use campfire_log::LogEvent;
use campfire_store::EXIT_WAIT;
use serde::Deserialize;
use tracing::error;

use crate::log_writer::LogLines;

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

/// The process's panic hook: it logs each panic as `Panicked`, waits for the workers of the
/// log's streams to write what they hold, then runs the hook that stood before it, std's, which
/// prints the panic and its backtrace. A build that aborts on a panic ends right after the hook,
/// so without the wait each stream would lose its buffer, the panic's own line with it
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
    /// Puts the hook before the one the process holds, with the layers' handles of the log's
    /// `streams`. The hook is the process's one, as std keeps it, so a binary installs it once,
    /// as its log starts.
    pub(crate) fn install(streams: impl IntoIterator<Item = LogLines>) {
        let streams: Vec<LogLines> = streams.into_iter().collect();
        let before = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            Panicked::of(info).log();
            for LogLines(stream) in &streams {
                // Whether the worker wrote all, the panic goes on: a stream that stopped is its
                // holder's to report.
                let _ = stream.drain(EXIT_WAIT);
            }
            before(info);
        }));
    }
}

#[cfg(test)]
mod tests;
