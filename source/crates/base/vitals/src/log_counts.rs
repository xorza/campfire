use crate::shared_counter::SharedCounter;

/// The events the process's log took at Warn and at Error, whatever its filters write, which its
/// layer counts on the thread that logs, so an error a dependency logs and drops counts where no
/// API of its tells it (02-engine-core.md, The log counts its events by level); and the lines its
/// streams lost while their buffers were full, which their workers count as room comes back
/// (02-engine-core.md, Each writer counts what it writes).
#[derive(Debug, Default)]
pub struct LogCounts {
    pub warnings: SharedCounter,
    pub errors: SharedCounter,
    pub lines_lost: SharedCounter,
}
