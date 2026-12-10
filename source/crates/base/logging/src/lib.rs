//! A binary's log output: text on standard error, JSON lines into a file on request, which a
//! worker of `store` writes, and to a console once it starts; a panic is an event of it. A binary starts `Logging` once,
//! first thing in `main`, and reads its command line through `Logging::command_line`, which
//! prints clap's help and logs its refusal.

mod error;
mod log_file;
mod log_tap;
mod logging;
mod panic_log;

pub use crate::log_file::{LinesLost, LogFile};
pub use crate::log_tap::LogTap;
pub use crate::logging::{LogOutputs, Logging};
pub use crate::panic_log::Panicked;
