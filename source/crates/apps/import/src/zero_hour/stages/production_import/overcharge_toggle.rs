use std::collections::BTreeMap;

use campfire_abilities::CastData;
use campfire_actions::{ActionKeys, SecondCost, ShareCost, Targeting, Toggle};
use campfire_codec::TomlTable;
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::{Number, Ranked, Scalar, Stat, TextId};

use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;

/// What a plant's `OverchargeBehavior` converts to (09-zero-hour.md, An overcharge is a toggle
/// of its plant): a toggle of the plant that drains each second `drain`, a share of its most
/// life, below `floor`, a share of it, turning off, none for a floor of 0, and holds while on
/// the modifier `bonus` names, which adds the plant's `EnergyBonus` to its power.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OverchargeToggle {
    pub(crate) drain: Num,
    pub(crate) floor: Option<Num>,
    pub(crate) bonus: DeclaredName,
}

impl OverchargeToggle {
    /// The name of the modifier of a plant whose `EnergyBonus` is `bonus`, one for each bonus.
    pub(crate) fn bonus_name(bonus: i32) -> DeclaredName {
        let name = if bonus < 0 {
            format!("overcharge_less_{}", bonus.unsigned_abs())
        } else {
            format!("overcharge_{bonus}")
        };
        DeclaredName::new(&name).expect("a name of a word and a number")
    }

    /// The modifier of a plant whose `EnergyBonus` is `bonus`, which adds it to the stat
    /// `power`.
    pub(crate) fn bonus_modifier(bonus: i32, power: &Stat) -> ImportedModifier {
        let given = (bonus != 0).then(|| (power.clone(), Number::from(i64::from(bonus))));
        ImportedModifier::adding(given)
    }

    /// Its keys: no target, its name `message`, and its drain of the pool `life`.
    pub(crate) fn keys(&self, life: &DeclaredName, message: &TextId) -> ActionKeys {
        let share = |share: Num| Ranked::One(Number::Value(Scalar::Decimal(share)));
        let cost = SecondCost::Share(ShareCost {
            share: share(self.drain),
            off_below: self.floor.map(share),
        });
        ActionKeys {
            name: Some(message.clone()),
            toggle: Some(Toggle::CostPerSecond(BTreeMap::from([(
                life.clone(),
                cost,
            )]))),
            hold: Some(self.bonus.clone()),
            ..ActionKeys::new(Targeting::None)
        }
    }

    /// Its table under `[actions]`, of `keys`: a cast's section.
    pub(crate) fn table(keys: &ActionKeys) -> TomlTable {
        keys.table(&CastData {})
    }
}
