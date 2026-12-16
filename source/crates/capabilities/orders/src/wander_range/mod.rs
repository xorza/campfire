use std::num::NonZeroU64;

use campfire_math::{Num, Rng};
use serde::{Deserialize, Serialize};

use crate::error::InvertedRange;

/// A range of whole meters a wanderer's step draws one axis of its offset from, `[low, high]`,
/// the low end at most the high (04-capabilities/control.md, A unit may wander).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "[i16; 2]", into = "[i16; 2]")]
pub struct WanderRange {
    low: i16,
    high: i16,
}

impl TryFrom<[i16; 2]> for WanderRange {
    type Error = InvertedRange;

    fn try_from([low, high]: [i16; 2]) -> Result<Self, InvertedRange> {
        Self::new(low, high).ok_or(InvertedRange)
    }
}

impl From<WanderRange> for [i16; 2] {
    fn from(range: WanderRange) -> Self {
        [range.low, range.high]
    }
}

impl WanderRange {
    /// The range from `low` to `high`; none for a `low` above `high`.
    pub const fn new(low: i16, high: i16) -> Option<Self> {
        if low > high {
            return None;
        }
        Some(Self { low, high })
    }

    /// A whole number of meters from its low end to its high, each as likely, drawn from `rng`, as
    /// `GameLogicRandomValue` draws an integer.
    pub(crate) fn draw(self, rng: &mut Rng) -> Num {
        let span = u64::from(self.high.abs_diff(self.low)) + 1;
        let drawn = rng.below(NonZeroU64::new(span).expect("a span holds its low end"));
        let drawn = i64::try_from(drawn).expect("a span of i16 fits i64");
        Num::int(i64::from(self.low) + drawn)
    }
}

#[cfg(test)]
mod tests;
