use bevy_reflect::Reflect;
use campfire_net_sync::InputTimelineSetup;

use crate::rollback_mode::RollbackMode;

/// How the client checks for a rollback, and how far one may go.
#[derive(Debug, Clone, Copy, Reflect)]
pub struct RollbackSetup {
    /// How a confirmed state that differs from the prediction triggers a rollback.
    pub mode: RollbackMode,
    /// Upper bound on the number of ticks we can roll back.
    ///
    /// A non-zero [`InputTimelineSetup::max_predicted_ticks`] can lower the effective bound. A
    /// rollback asked for past the effective bound runs none, and logs why.
    pub max_rollback_ticks: u16,
}

impl Default for RollbackSetup {
    fn default() -> Self {
        Self {
            mode: RollbackMode::Check,
            max_rollback_ticks: 20,
        }
    }
}

impl RollbackSetup {
    /// Maximum rollback depth after applying the input timing configuration's prediction limit.
    ///
    /// `max_predicted_ticks` bounds how far ahead the local simulation can be, so rollback
    /// state older than that cannot be needed.
    pub fn effective_max_rollback_ticks(&self, input_setup: &InputTimelineSetup) -> u16 {
        self.max_rollback_ticks
            .min(input_setup.max_predicted_ticks())
    }
}
