use std::num::{NonZeroU64, NonZeroUsize};

use campfire_math::SplitMix64;

/// What the client draws for what it shows from a seed, as a look's pick, an effect's spread or
/// a sound's loss: `SplitMix64`'s words, as `campfire_math` draws them, none of them the sim's.
#[derive(Debug, Clone)]
pub(crate) struct ViewDice(SplitMix64);

impl ViewDice {
    pub(crate) const fn new(seed: u64) -> Self {
        Self(SplitMix64::new(seed))
    }

    /// A whole number below `count`, uniformly, as `SplitMix64::below` draws.
    pub(crate) fn below(&mut self, count: NonZeroUsize) -> usize {
        let count = NonZeroU64::try_from(count).expect("a usize fits u64");
        usize::try_from(self.0.below(count)).expect("below a usize")
    }

    /// One of `items`, each as likely; none of none, which draws nothing.
    pub(crate) fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        let count = NonZeroUsize::new(items.len())?;
        Some(&items[self.below(count)])
    }

    /// A share from 0 up to 1, 1 not among them, of 24 bits of a draw, which an `f32` holds whole.
    #[expect(clippy::cast_precision_loss, reason = "24 bits fit an f32 whole")]
    pub(crate) fn share(&mut self) -> f32 {
        (self.0.next_u64() >> 40) as f32 / (1_u32 << 24) as f32
    }

    /// A number from `least` to `most`, uniformly, as `share` draws.
    pub(crate) fn between(&mut self, least: f32, most: f32) -> f32 {
        least + (most - least) * self.share()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draw_is_splitmix64_s_of_its_seed() {
        // SplitMix64 of seed 0 first gives 0xE220A8397B1DCDAF, whose top 24 bits are 0xE220A8,
        // a share of 14819496 / 2²⁴.
        let mut dice = ViewDice::new(0);
        assert_eq!(dice.share(), 14_819_496.0 / 16_777_216.0);
        // Seed 7's first three words, times 3, fall in thirds 1, 0 and 2 of 2⁶⁴, none rejected.
        let three = NonZeroUsize::new(3).unwrap();
        let mut dice = ViewDice::new(7);
        assert_eq!([(); 3].map(|()| dice.below(three)), [1, 0, 2]);
        // A pick is the item at the place drawn, and of no item none, with no draw.
        let mut dice = ViewDice::new(7);
        assert_eq!(dice.pick::<u8>(&[]), None);
        let picked = [(); 3].map(|()| dice.pick(&[10, 20, 30]).copied());
        assert_eq!(picked, [Some(20), Some(10), Some(30)]);
        let share = 14_819_496.0 / 16_777_216.0;
        assert_eq!(ViewDice::new(0).between(2.0, 4.0), 2.0 + 2.0 * share);
    }
}
