use std::time::Duration;

/// How long an exit waits for a disk: a writer's close for the write its worker runs, and a panic
/// for the log file's. Far past a write of a buffer to a disk that answers, and short for a
/// supervisor, or a player, that waits for the process to end
/// (02-engine-core.md, An exit waits two seconds for a disk).
pub const EXIT_WAIT: Duration = Duration::from_secs(2);
