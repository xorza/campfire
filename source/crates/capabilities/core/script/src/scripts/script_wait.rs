use campfire_common::Ticks;
use campfire_sim::MatchRate;

use crate::scripts::error::ApiError;
use crate::scripts::script_arg::ms_script_arg;

/// A time a script gives in milliseconds until something may happen, which may be at once: in
/// ticks at the match's rate, rounded up, so nothing happens early, and 0 for 0. A negative time,
/// or one too long to count, fails the call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptWait(Ticks);

impl ScriptWait {
    /// `ms` at `rate`, or why it is refused.
    pub fn of(rate: MatchRate, ms: i64) -> Result<Self, ApiError> {
        let ms = u64::try_from(ms).map_err(|_| ApiError::NegativeTime)?;
        rate.ticks(ms).map(Self).ok_or(ApiError::TimeTooLarge)
    }

    pub const fn get(self) -> Ticks {
        self.0
    }
}

ms_script_arg!(ScriptWait);
