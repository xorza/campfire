//! The one crate of the workspace whose code differs by OS (02-engine-core.md, Platform): each
//! entity here keeps one promise on every OS behind one interface, and `os`, one file for each OS
//! family, keeps it the way its OS can.

#![expect(
    clippy::disallowed_types,
    reason = "the OS's files, which clippy.toml denies the crates above the platform"
)]
#![expect(
    clippy::disallowed_methods,
    reason = "the OS's file calls, which clippy.toml denies the crates above the platform"
)]
// A float's rounding and its NaNs differ by target and by a thread's flags, so the sim computes
// in none (07-determinism-core.md, One step: an `i128`, rounded once).
#![warn(clippy::float_arithmetic)]

mod available_memory;
mod background;
mod debug_split;
mod default_gateway;
mod dual_stack;
mod durable_name;
mod executable_name;
#[cfg(feature = "internals")]
mod file_link;
mod no_follow;
mod positional_read;
mod process_counts;
mod shared_port;
mod stop_signals;
mod user_only;

// An OS of neither family names no file here, so the build fails where no promise is kept.
#[cfg_attr(unix, path = "unix.rs")]
#[cfg_attr(windows, path = "windows.rs")]
mod os;

pub use crate::available_memory::AvailableMemory;
pub use crate::background::Background;
pub use crate::debug_split::{BuildVar, DebugSplit, MoveBy, SplitMove};
pub use crate::default_gateway::DefaultGateway;
pub use crate::dual_stack::DualStack;
pub use crate::durable_name::DurableName;
pub use crate::executable_name::ExecutableName;
pub use crate::no_follow::{NoFollow, NoFollowOpen};
pub use crate::positional_read::PositionalRead;
pub use crate::process_counts::{
    ContextSwitches, PageFaults, ProcessCounts, ProcessReading, StorageBytes,
};
pub use crate::shared_port::SharedPort;
pub use crate::stop_signals::StopSignals;
pub use crate::user_only::{Exposure, UserOnly};

/// What the tests of the engine's crates use of the platform: a link.
#[cfg(feature = "internals")]
pub mod internals {
    pub use crate::file_link::FileLink;
}
