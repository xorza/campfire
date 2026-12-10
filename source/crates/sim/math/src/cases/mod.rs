use std::fmt::{self, Write as _};
use std::ops::{Bound, RangeBounds};
use std::thread;

/// The cases of a property test: `COUNT` of them, each drawing its inputs from one stream of
/// SplitMix64 from `SEED`, so a failure repeats on every run and every platform, and none written
/// to a file, as a case that failed once is written as a test of its own (07-determinism-core.md,
/// Property tests run a fixed seed). A failing case names its index and what it drew.
#[derive(Debug)]
pub(crate) struct Cases;

/// The stream a property's cases draw their inputs from, and what the case under way drew, which
/// a failure prints.
#[derive(Debug)]
pub(crate) struct Draw {
    state: u64,
    case: u32,
    drawn: String,
}

impl Cases {
    /// The cases of each property.
    pub(crate) const COUNT: u32 = 10_000;

    /// The seed of every property test's inputs.
    const SEED: u64 = 0x00C0_FFEE;

    /// Runs `property` on each case, in order, on one stream; a case it passes over by returning
    /// early counts as run.
    pub(crate) fn check(mut property: impl FnMut(&mut Draw)) {
        let mut draw = Draw::new(Self::SEED);
        for case in 0..Self::COUNT {
            draw.case = case;
            draw.drawn.clear();
            property(&mut draw);
        }
    }
}

impl Draw {
    const fn new(seed: u64) -> Self {
        Self {
            state: seed,
            case: 0,
            drawn: String::new(),
        }
    }

    /// A value of all of `T`'s.
    pub(crate) fn value<T: CaseValue>(&mut self) -> T {
        self.range(..)
    }

    /// A value of `range`, each as likely; a range of none is a test's error.
    pub(crate) fn range<T: CaseValue>(&mut self, range: impl RangeBounds<T>) -> T {
        let low = match range.start_bound() {
            Bound::Included(&low) => low.offset(),
            Bound::Excluded(&low) => low.offset() + 1,
            Bound::Unbounded => T::LEAST.offset(),
        };
        let high = match range.end_bound() {
            Bound::Included(&high) => high.offset(),
            Bound::Excluded(&high) => high.offset().checked_sub(1).expect("a range of values"),
            Bound::Unbounded => T::MOST.offset(),
        };
        assert!(low <= high, "a range of values");
        let value = T::of_offset(low + self.up_to(high - low));
        write!(self.drawn, "{value:?} ").expect("text writes into a string");
        value
    }

    /// One of `count` choices, each as likely, as a strategy of several ways picks its way.
    pub(crate) fn pick(&mut self, count: usize) -> usize {
        let last = u128::try_from(count - 1).expect("a count fits u128");
        usize::try_from(self.up_to(last)).expect("a choice of a count")
    }

    /// A value from 0 to `most`, each as likely: the words drawn masked to `most`'s bits, again
    /// until one is no more than `most`, which takes fewer than two draws on average; 0 for a
    /// `most` of 0, with no draw.
    fn up_to(&mut self, most: u128) -> u128 {
        if most == 0 {
            return 0;
        }
        let mask = u128::MAX >> most.leading_zeros();
        loop {
            let word = ((u128::from(self.next()) << 64) | u128::from(self.next())) & mask;
            if word <= most {
                return word;
            }
        }
    }

    /// SplitMix64's next word.
    const fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut word = self.state;
        word = (word ^ (word >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        word = (word ^ (word >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        word ^ (word >> 31)
    }
}

/// A failing case's index and inputs, printed as its panic unwinds.
impl Drop for Draw {
    fn drop(&mut self) {
        if thread::panicking() {
            eprintln!(
                "the property failed at case {} of seed {:#x}, of the inputs {}",
                self.case,
                Cases::SEED,
                self.drawn
            );
        }
    }
}

/// A type a case draws: its values in order, each at its offset from its least.
pub(crate) trait CaseValue: Copy + fmt::Debug {
    const LEAST: Self;
    const MOST: Self;

    fn offset(self) -> u128;

    fn of_offset(offset: u128) -> Self;
}

/// `CaseValue` of each unsigned integer, at its own value.
macro_rules! unsigned {
    ($($type:ty),*) => {$(
        impl CaseValue for $type {
            const LEAST: Self = Self::MIN;
            const MOST: Self = Self::MAX;

            fn offset(self) -> u128 {
                u128::from(self)
            }

            fn of_offset(offset: u128) -> Self {
                Self::try_from(offset).expect("an offset of the type's")
            }
        }
    )*};
}

/// `CaseValue` of each signed integer of 64 bits at most, at its distance from its least.
macro_rules! signed {
    ($($type:ty),*) => {$(
        impl CaseValue for $type {
            const LEAST: Self = Self::MIN;
            const MOST: Self = Self::MAX;

            fn offset(self) -> u128 {
                (i128::from(self) - i128::from(Self::MIN)).cast_unsigned()
            }

            fn of_offset(offset: u128) -> Self {
                Self::try_from(offset.cast_signed() + i128::from(Self::MIN))
                    .expect("an offset of the type's")
            }
        }
    )*};
}

unsigned!(u8, u32, u64, u128);
signed!(i64);

/// `i128` at its distance from its least: its bits with the sign's flipped.
impl CaseValue for i128 {
    const LEAST: Self = Self::MIN;
    const MOST: Self = Self::MAX;

    fn offset(self) -> u128 {
        self.cast_unsigned() ^ (1 << 127)
    }

    fn of_offset(offset: u128) -> Self {
        (offset ^ (1 << 127)).cast_signed()
    }
}

impl CaseValue for bool {
    const LEAST: Self = false;
    const MOST: Self = true;

    fn offset(self) -> u128 {
        u128::from(self)
    }

    fn of_offset(offset: u128) -> Self {
        offset == 1
    }
}

#[cfg(test)]
mod tests;
