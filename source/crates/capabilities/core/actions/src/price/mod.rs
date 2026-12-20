use campfire_math::Num;
use campfire_players::ResourceAmount;

/// What a player pays of an action's cost in its resources: each amount times its scale, rounded
/// down, as `calcCostToBuild` truncates (04-capabilities/production.md, A player's modifiers may
/// change its prices). The scale is never below 0.
///
/// A scale stands for a share data writes in decimals, as 10 % off, which a `Num` holds to half
/// its last bit: a product that lies below a whole number by no more than that error times its
/// amount is that whole number, as 800 at 90 % is 720 and not the 719.99998 its bits make.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Price(Num);

impl Price {
    /// The whole cost.
    pub const FULL: Self = Self(Num::ONE);

    /// None of the cost, as a read of whether an action may start whatever its player holds
    /// prices it.
    pub const NONE: Self = Self(Num::ZERO);

    /// The price of a cost share `share` over the whole: times one plus the share, none below
    /// nothing.
    pub fn of_share(share: Num) -> Self {
        Self(Num::ONE.saturating_add(share).max(Num::ZERO))
    }

    /// What it pays of `cost`, an amount an action's cost holds, none below 0: its amount times
    /// the scale, rounded down, at most the most an amount holds.
    pub fn of(self, cost: ResourceAmount) -> ResourceAmount {
        debug_assert!(cost.amount >= 0, "a cost of no amount below 0");
        let amount = i128::from(cost.amount);
        // In halves of the scale's last bit, the product, and its error: half a bit of the
        // scale, times the amount.
        let doubled = (amount * i128::from(self.0.to_bits())).saturating_mul(2);
        let unit = 1 << (Num::FRAC_BITS + 1);
        let whole = doubled >> (Num::FRAC_BITS + 1);
        let short = (whole + 1) * unit - doubled;
        let paid = if short < unit && short <= amount {
            whole + 1
        } else {
            whole
        };
        ResourceAmount {
            resource: cost.resource,
            amount: i64::try_from(paid).unwrap_or(i64::MAX),
        }
    }

    /// What it pays of each of `costs`, in their order, into `paid`, which it clears first.
    pub fn of_all(self, costs: &[ResourceAmount], paid: &mut Vec<ResourceAmount>) {
        paid.clear();
        paid.extend(costs.iter().map(|&cost| self.of(cost)));
    }
}

#[cfg(test)]
mod tests;
