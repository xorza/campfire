use std::time::Duration;

/// The waits between a retry and the next, as AWS's "full jitter" draws them: each at random
/// below a bound that starts at its first and doubles with each try up to its longest, so the
/// clients that lost one server do not all come back in one instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FullJitter {
    first: Duration,
    /// How many times the bound doubles from the first to the longest.
    doublings: u32,
}

impl FullJitter {
    /// The waits of bound `first`, doubling up to `longest`, the first doubled a whole number of
    /// times.
    pub const fn new(first: Duration, longest: Duration) -> Self {
        let ratio = longest.as_nanos() / first.as_nanos();
        assert!(
            ratio.is_power_of_two() && first.as_nanos() * ratio == longest.as_nanos(),
            "the longest wait is the first doubled"
        );
        Self {
            first,
            doublings: ratio.ilog2(),
        }
    }

    /// The wait before try `tries`, after the first, `random`'s share of its bound.
    pub fn wait(&self, tries: u32, random: [u8; 8]) -> Duration {
        let bound = self.first * (1 << tries.min(self.doublings));
        let draw = u64::from_le_bytes(random);
        let nanos = (bound.as_nanos() * u128::from(draw)) >> 64;
        Duration::from_nanos(u64::try_from(nanos).expect("below the bound"))
    }
}

#[cfg(test)]
mod tests;
