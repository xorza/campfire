use std::process::Command;

use crate::os::Native;

/// Processes that take only the processor time no other process wants, as a build or a test run
/// beside a game: `SCHED_IDLE` on Linux, nice 19 on macOS, `IDLE_PRIORITY_CLASS` on Windows, the
/// lowest each lets a user give, which the processes they start inherit, as each names none of
/// its own.
#[derive(Debug)]
pub struct Background;

impl Background {
    /// Makes `command` start its process in the background; on Windows its creation flags become
    /// the idle class's alone.
    pub fn set(command: &mut Command) {
        Native::set_background(command);
    }
}
