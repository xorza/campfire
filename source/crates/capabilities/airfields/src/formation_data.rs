use std::num::NonZeroU8;

use campfire_math::Num;
use serde::Deserialize;

/// A run's `formation`: `count` aircraft, `spacing` meters apart down each arm of their V behind
/// the lead, whose drops land at the run's point plus their offset in the V times `1 − converge`,
/// every one's but the lead's a draw within `scatter` meters further (04-capabilities/airfields.md,
/// A formation is a V behind its lead).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormationData {
    pub count: NonZeroU8,
    #[serde(default)]
    pub spacing: Num,
    #[serde(default)]
    pub converge: Num,
    #[serde(default)]
    pub scatter: Num,
}

/// One aircraft.
impl Default for FormationData {
    fn default() -> Self {
        Self {
            count: NonZeroU8::MIN,
            spacing: Num::ZERO,
            converge: Num::ZERO,
            scatter: Num::ZERO,
        }
    }
}
