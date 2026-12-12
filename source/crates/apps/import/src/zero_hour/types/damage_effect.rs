use campfire_codec::TomlValue;
use campfire_common::DeclaredName;
use campfire_values::Number;
use serde::Serialize;

use crate::zero_hour::format::ini::damage_type::DamageType;

/// A listed damage as the mode's data writes it, `damage = { amount, kind }`, at the unit its
/// action reached.
#[derive(Debug, Serialize)]
pub(crate) struct DamageEffect {
    damage: Damage,
}

#[derive(Debug, Serialize)]
struct Damage {
    amount: Number,
    kind: DeclaredName,
}

impl DamageEffect {
    /// The damage of `amount` of `kind`.
    pub(crate) fn new(amount: Number, kind: DamageType) -> Self {
        Self {
            damage: Damage {
                amount,
                kind: kind.kind(),
            },
        }
    }

    /// The list of it alone, as an action's `on_resolve` holds it.
    pub(crate) fn list(self) -> TomlValue {
        TomlValue::of(&[self])
    }
}
