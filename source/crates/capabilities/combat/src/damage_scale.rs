use campfire_math::{Num, Rounding};
use campfire_units::StatId;
use campfire_values::{DamageKind, NameId};

/// The stat that scales the damage a unit takes, and the kinds it spares, as the mode's
/// `damage_scale` names them (04-capabilities/combat.md, A stat scales the damage a unit takes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DamageScale {
    pub(crate) stat: StatId,
    pub(crate) spares: Box<[DamageKind]>,
}

impl DamageScale {
    /// What a unit of the stats `values` takes of `amount` of `kind` past its armor: `amount`
    /// times one plus its stat, at least 0, rounded down as its armor rounds; the whole of a kind
    /// it spares.
    pub(crate) fn take(&self, values: &[Num], kind: DamageKind, amount: Num) -> Num {
        if self.spares.contains(&kind) {
            return amount;
        }
        let scale = Num::ONE
            .saturating_add(values[self.stat.index()])
            .max(Num::ZERO);
        amount
            .checked_mul_div(scale, Num::ONE, Rounding::Floor)
            .unwrap_or(Num::MAX)
    }
}
