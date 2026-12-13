use campfire_codec::TomlValue;
use campfire_common::DeclaredName;
use campfire_values::Number;
use serde::Serialize;

use crate::zero_hour::format::ini::damage_type::DamageType;
use crate::zero_hour::format::ini::death_type::DeathType;

/// A listed damage as the mode's data writes it, `damage = { amount, kind, death }`, at the unit
/// its action reached, of no `death` for a kill of `NORMAL`, the mode's first death kind.
#[derive(Debug, Serialize)]
pub(crate) struct DamageEffect {
    damage: Damage,
}

#[derive(Debug, Serialize)]
struct Damage {
    amount: Number,
    kind: DeclaredName,
    #[serde(skip_serializing_if = "Option::is_none")]
    death: Option<DeclaredName>,
}

impl DamageEffect {
    /// `HUGE_DAMAGE_AMOUNT`, the damage of a crush, a squish and a suicide, which passes any life
    /// an armor lets it reach.
    pub(crate) const HUGE: i64 = 999_999;

    /// The damage of `amount` of `kind`, which kills by `death`.
    pub(crate) fn new(amount: Number, kind: DamageType, death: DeathType) -> Self {
        Self {
            damage: Damage {
                amount,
                kind: kind.kind(),
                death: (death != DeathType::Normal).then(|| death.kind()),
            },
        }
    }

    /// The list of it alone, as an action's `on_resolve` holds it.
    pub(crate) fn list(self) -> TomlValue {
        TomlValue::of(&[self])
    }
}
