use core::error::Error;
use core::fmt;

use campfire_math::{Num, Rounding};

/// A probability: a `Num` from 0 to 1, which a draw compares against 24 bits of a word, as
/// `Rng::chance` does (11-net-stack/time.md, One number type).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Probability(Num);

/// A number below 0 or above 1, which is no probability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotProbability(pub Num);

impl fmt::Display for NotProbability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} is no probability: one lies from 0 to 1", self.0)
    }
}

impl Error for NotProbability {}

impl Probability {
    pub const NEVER: Self = Self(Num::ZERO);
    pub const ALWAYS: Self = Self(Num::ONE);

    /// `thousandths` / 1000, to the nearest 2^-24.
    ///
    /// # Panics
    ///
    /// When `thousandths` is above 1000.
    pub fn per_mille(thousandths: u16) -> Self {
        assert!(thousandths <= 1000, "a probability is at most 1000 ‰");
        let share = Num::int(i64::from(thousandths)).checked_div_int(1000, Rounding::NearestEven);
        Self(share.expect("a share of a thousand fits"))
    }

    pub const fn get(self) -> Num {
        self.0
    }

    /// Half of it, to the nearest 2^-24, a tie to the even step.
    pub(crate) fn half(self) -> Self {
        let half = self.0.checked_div_int(2, Rounding::NearestEven);
        Self(half.expect("a half fits"))
    }
}

impl TryFrom<Num> for Probability {
    type Error = NotProbability;

    fn try_from(value: Num) -> Result<Self, NotProbability> {
        if (Num::ZERO..=Num::ONE).contains(&value) {
            Ok(Self(value))
        } else {
            Err(NotProbability(value))
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_math::Num;

    use crate::probability::{NotProbability, Probability};

    /// A probability is a number from 0 to 1, both ends among them, and no other; a share of a
    /// thousand is its nearest step of 2^-24, 2 ‰ being 33,554.4… steps; and a half rounds a tie
    /// to the even step.
    #[test]
    fn a_probability_lies_from_0_to_1() {
        let step = Num::from_bits(1);
        assert_eq!(Probability::try_from(Num::ZERO), Ok(Probability::NEVER));
        assert_eq!(Probability::try_from(Num::ONE), Ok(Probability::ALWAYS));
        for outside in [Num::ZERO - step, Num::ONE + step, Num::int(2)] {
            assert_eq!(Probability::try_from(outside), Err(NotProbability(outside)));
        }
        let outside = NotProbability(Num::int(2)).to_string();
        assert_eq!(outside, "2 is no probability: one lies from 0 to 1");
        assert_eq!(Probability::per_mille(0), Probability::NEVER);
        assert_eq!(Probability::per_mille(1000), Probability::ALWAYS);
        assert_eq!(Probability::per_mille(2).get(), Num::from_bits(33_554));
        assert_eq!(Probability::per_mille(500).get(), Num::HALF);
        assert_eq!(Probability::ALWAYS.half().get(), Num::HALF);
        // 3 steps halve to 1.5, a tie, which goes to 2, and 1 step to 0.5, which goes to 0.
        let steps = |steps| Probability::try_from(Num::from_bits(steps)).unwrap();
        assert_eq!(steps(3).half(), steps(2));
        assert_eq!(steps(1).half(), steps(0));
    }

    #[test]
    #[should_panic(expected = "a probability is at most 1000 ‰")]
    fn a_share_above_a_thousand_is_refused() {
        Probability::per_mille(1001);
    }
}
