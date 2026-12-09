use std::num::NonZeroI64;

use campfire_math::{Num, Rounding, Vec3};
use campfire_sim::MatchRate;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

/// How far a dash or an exit carries its unit in one tick, in meters: more than 0, as a move of
/// no step never ends, and at most twice the world's bound, a distance within it from a place
/// within it, so a step past a body's reach fits a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct ForcedStep(Num);

impl ForcedStep {
    /// The longest step, twice the world's bound.
    const MAX_BITS: i64 = 2 * Vec3::BOUND.to_bits();

    /// `None` for a step of 0 or less, or of more than twice the world's bound.
    pub const fn new(step: Num) -> Option<Self> {
        if step.to_bits() <= 0 || step.to_bits() > Self::MAX_BITS {
            return None;
        }
        Some(Self(step))
    }

    /// `speed` meters a second at `rate`, rounded once, to the nearest, a tie to the even;
    /// `None` when that is no step, as of a speed that moves less than half a bit a tick.
    pub fn of_speed(speed: Num, rate: MatchRate) -> Option<Self> {
        let hz = NonZeroI64::from(rate.hz()).get();
        speed
            .checked_div_int(hz, Rounding::NearestEven)
            .and_then(Self::new)
    }

    pub const fn get(self) -> Num {
        self.0
    }

    /// This step sped up by `gain`, to `most` at the most, as a roll gains its acceleration each
    /// tick to its unit's own step.
    #[must_use]
    pub fn sped_up(self, gain: Self, most: Self) -> Self {
        Self((self.0 + gain.0).min(most.0))
    }
}

/// A snapshot is untrusted, so a step that never ends its move, or past the bound, fails to
/// decode.
impl<'de> Deserialize<'de> for ForcedStep {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(Num::deserialize(deserializer)?)
            .ok_or_else(|| D::Error::custom("a forced step of none, or past twice the bound"))
    }
}

#[cfg(test)]
mod tests;
