use campfire_math::Num;
use campfire_values::NameId;

use crate::contracts::pool_id::PoolId;

/// What an action costs in each pool, 0 in a pool it does not name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PoolCost([Num; PoolId::LIMIT]);

impl PoolCost {
    /// The cost of `amounts`, each not negative, a pool named at most once.
    pub fn new(amounts: impl IntoIterator<Item = (PoolId, Num)>) -> Self {
        let mut cost = Self::default();
        for (pool, amount) in amounts {
            assert!(amount >= Num::ZERO, "a cost is not negative");
            assert_eq!(cost.0[pool.index()], Num::ZERO, "a pool is named once");
            cost.0[pool.index()] = amount;
        }
        cost
    }

    pub const fn get(&self, pool: PoolId) -> Num {
        self.0[pool.get() as usize]
    }

    /// The cost of this and `other` together; `None` past what a pool holds.
    pub fn checked_add(&self, other: &Self) -> Option<Self> {
        let mut both = *self;
        for (sum, &amount) in both.0.iter_mut().zip(&other.0) {
            *sum = sum.checked_add(amount)?;
        }
        Some(both)
    }

    /// Each pool it costs something in, with the amount.
    pub fn iter(&self) -> impl Iterator<Item = (PoolId, Num)> + '_ {
        (0..).zip(self.0).filter_map(|(at, amount)| {
            let pool = PoolId::new(at).expect("a cost holds a place a pool");
            (amount > Num::ZERO).then_some((pool, amount))
        })
    }
}

#[cfg(test)]
mod tests;
