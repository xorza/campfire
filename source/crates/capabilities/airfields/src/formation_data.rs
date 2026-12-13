use std::num::NonZeroU8;

use campfire_math::Num;
use serde::Deserialize;

/// A run's `formation`: `count` aircraft, `spacing` meters apart down each arm of their V behind
/// the lead (strikes-from-the-air.md, A formation is a V behind its lead).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormationData {
    pub count: NonZeroU8,
    #[serde(default)]
    pub spacing: Num,
}

/// One aircraft.
impl Default for FormationData {
    fn default() -> Self {
        Self {
            count: NonZeroU8::MIN,
            spacing: Num::ZERO,
        }
    }
}
