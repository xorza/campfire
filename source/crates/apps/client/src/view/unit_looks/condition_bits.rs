use std::ops::{BitAnd, BitOr, BitOrAssign, BitXor, Not};

/// Tested conditions of a package, a bit each by its test's place: those a unit holds, or those a
/// set or a model reads. Its `MOST` holds twice Zero Hour's 118 model conditions, as a package's
/// tests are its looks' conditions, upgrades' among them, beside those of the game's own flags.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ConditionBits([u64; WORDS]);

/// Words of 64 bits a set holds.
const WORDS: usize = 4;

impl ConditionBits {
    /// The most tests a package's conditions hold, a bit each.
    pub(crate) const MOST: usize = WORDS * 64;
    pub(crate) const NONE: Self = Self([0; WORDS]);

    /// The test at `at` alone.
    pub(crate) const fn bit(at: usize) -> Self {
        assert!(at < Self::MOST, "a test of a package's most");
        let mut words = [0; WORDS];
        words[at / 64] = 1 << (at % 64);
        Self(words)
    }

    /// Whether it holds the test at `at`.
    pub(crate) const fn holds(self, at: usize) -> bool {
        (self.0[at / 64] >> (at % 64)) & 1 == 1
    }

    /// Whether it holds no test.
    pub(crate) fn is_empty(self) -> bool {
        self == Self::NONE
    }

    /// How many tests it holds.
    pub(crate) fn count(self) -> u32 {
        self.0.iter().map(|word| word.count_ones()).sum()
    }

    fn zip(self, other: Self, op: impl Fn(u64, u64) -> u64) -> Self {
        Self(std::array::from_fn(|at| op(self.0[at], other.0[at])))
    }
}

impl BitAnd for ConditionBits {
    type Output = Self;

    fn bitand(self, other: Self) -> Self {
        self.zip(other, |one, two| one & two)
    }
}

impl BitOr for ConditionBits {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        self.zip(other, |one, two| one | two)
    }
}

impl BitOrAssign for ConditionBits {
    fn bitor_assign(&mut self, other: Self) {
        *self = *self | other;
    }
}

impl BitXor for ConditionBits {
    type Output = Self;

    fn bitxor(self, other: Self) -> Self {
        self.zip(other, |one, two| one ^ two)
    }
}

impl Not for ConditionBits {
    type Output = Self;

    fn not(self) -> Self {
        Self(self.0.map(|word| !word))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_holds_each_test_by_its_bit_across_its_words() {
        // Bits 0, 63, 64 and 255: the first and last of the first word, the first of the second,
        // and the last of the fourth.
        let held = [0, 63, 64, 255].map(ConditionBits::bit);
        let all = held.iter().fold(ConditionBits::NONE, |all, &bit| all | bit);
        assert_eq!(all.count(), 4);
        assert_eq!(
            [0, 1, 62, 63, 64, 65, 254, 255].map(|at| all.holds(at)),
            [true, false, false, true, true, false, false, true]
        );
        // Of 63 and 64 against all four: both in common, 0 and 255 lacked.
        let read = ConditionBits::bit(63) | ConditionBits::bit(64);
        assert_eq!((read & all).count(), 2);
        assert_eq!(all & !read, held[0] | held[3]);
        assert_eq!(all ^ read, held[0] | held[3]);
        assert_eq!((!ConditionBits::NONE).count(), 256);
        assert!(ConditionBits::NONE.is_empty() && !all.is_empty());
        let mut grown = ConditionBits::NONE;
        grown |= held[3];
        assert_eq!(grown, held[3]);
    }
}
