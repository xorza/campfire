use campfire_math::{Num, Rounding};
use campfire_units::{PoolCost, PoolId};
use campfire_values::NameId;

/// A toggle's cost at one rank, in the caster's pools: paid as each attack goes off, or drained
/// a tick's share at a time of what each second costs (04-capabilities/actions.md, A toggle
/// drains each tick).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RankToggle {
    Attack(PoolCost),
    Second(ToggleDrain),
}

/// What a toggle drains each second from each pool it names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ToggleDrain([Option<PoolDrain>; PoolId::LIMIT]);

/// What a toggle drains each second from one pool, and the share of the pool's maximum below
/// which the pool turns it off, none for a pool that turns it off only as it empties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolDrain {
    pub per_second: DrainRate,
    pub off_below: Option<Num>,
}

/// A second's drain: an amount, or a share of the pool's maximum, each not negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrainRate {
    Amount(Num),
    Share(Num),
}

impl ToggleDrain {
    /// The drain of `pools`, a pool named at most once.
    pub fn new(pools: impl IntoIterator<Item = (PoolId, PoolDrain)>) -> Self {
        let mut drain = Self::default();
        for (pool, pool_drain) in pools {
            let held = &mut drain.0[pool.index()];
            assert!(held.is_none(), "a pool is named once");
            *held = Some(pool_drain);
        }
        drain
    }

    /// Each pool it drains, in pool order, with its drain.
    pub fn iter(&self) -> impl Iterator<Item = (PoolId, PoolDrain)> + '_ {
        (0..).zip(self.0).filter_map(|(at, pool_drain)| {
            let pool = PoolId::new(at).expect("a drain holds a place a pool");
            Some((pool, pool_drain?))
        })
    }
}

impl PoolDrain {
    /// What it drains each second from a pool of `max`: a share past the largest number is the
    /// largest, which empties any pool at once.
    pub fn per_second(self, max: Num) -> Num {
        match self.per_second {
            DrainRate::Amount(amount) => amount,
            DrainRate::Share(share) => Self::of_max(share, max),
        }
    }

    /// Whether a pool that holds `current` of `max` turns the toggle off: it is empty, or holds
    /// less than its share `off_below` of `max`.
    pub fn turns_off(self, current: Num, max: Num) -> bool {
        let below = |share| current < Self::of_max(share, max);
        current.to_bits() == 0 || self.off_below.is_some_and(below)
    }

    /// `share` of `max`, both not negative, the largest number past it.
    fn of_max(share: Num, max: Num) -> Num {
        share
            .checked_mul(max, Rounding::NearestEven)
            .unwrap_or(Num::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drain_takes_its_amount_or_its_share_and_turns_off_empty_or_below_its_floor() {
        let max = Num::int(200);
        let quarter = Num::from_bits(1 << (Num::FRAC_BITS - 2));
        let amount = PoolDrain {
            per_second: DrainRate::Amount(Num::int(8)),
            off_below: None,
        };
        let share = PoolDrain {
            per_second: DrainRate::Share(quarter),
            off_below: Some(quarter),
        };
        // 8 whatever the maximum; a quarter of 200, 50.
        assert_eq!(amount.per_second(max), Num::int(8));
        assert_eq!(share.per_second(max), Num::int(50));
        // Empty turns either off; a quarter of 200 is the floor, 50 not below it, a bit less so.
        assert!(amount.turns_off(Num::ZERO, max));
        assert!(!amount.turns_off(Num::from_bits(1), max));
        assert!(!share.turns_off(Num::int(50), max));
        assert!(share.turns_off(Num::int(50) - Num::from_bits(1), max));
        // A share whose product passes the largest number drains the largest, and its floor is
        // above any pool.
        let huge = PoolDrain {
            per_second: DrainRate::Share(Num::MAX),
            off_below: Some(Num::MAX),
        };
        assert_eq!(huge.per_second(max), Num::MAX);
        assert!(huge.turns_off(max, max));
    }
}
