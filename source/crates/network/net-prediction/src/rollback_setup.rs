use bevy_reflect::Reflect;

use crate::rollback_mode::RollbackMode;

/// How the client checks for a rollback. How far one may go is the input timeline's window
/// (`InputTimelineSetup::max_predicted_ticks`), so the client predicts no further than it rolls
/// back (11-net-stack/time.md, A client predicts no further than its rollback window).
#[derive(Debug, Clone, Copy, Default, Reflect)]
pub struct RollbackSetup {
    /// How a confirmed state that differs from the prediction triggers a rollback.
    pub mode: RollbackMode,
}
