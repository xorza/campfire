use campfire_common::DeclaredName;
use campfire_values::{Number, TagFilterData};

use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::stages::combat_import::imported_weapon::ModifierHit;

/// The mark a designator's hit leaves, a weapon's of `STATUS` of `FAERIE_FIRE`: its modifier,
/// `designated_<ms>`, of the tag `designated`, held for its `PrimaryDamage` in milliseconds, as
/// `ActiveBody::attemptDamage` sets the status for its amount (projectiles-that-can-be-shot.md, A
/// designator marks its target).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WeaponDesignation {
    ms: u32,
}

impl WeaponDesignation {
    /// The designation of `ms` milliseconds.
    pub(crate) const fn of(ms: u32) -> Self {
        Self { ms }
    }

    /// Its hit: its modifier, on every unit, as a status sets on any object.
    pub(crate) fn hit(self) -> ModifierHit {
        ModifierHit {
            victims: TagFilterData::default(),
            modifier: self.modifier_id(),
        }
    }

    /// The id of its modifier.
    pub(crate) fn modifier_id(self) -> DeclaredName {
        DeclaredName::new(&format!("designated_{}", self.ms)).expect("a short name")
    }

    /// Its modifier, of the tag `designated` of `names`, held for its time; a hit again renews it,
    /// as `StatusDamageHelper::doStatusDamage` resets the status's time.
    pub(crate) fn modifier(self, names: &RulesNames) -> ImportedModifier {
        ImportedModifier {
            duration_ms: Some(Number::from(i64::from(self.ms))),
            ..ImportedModifier::tagged(&names.designated)
        }
    }
}
