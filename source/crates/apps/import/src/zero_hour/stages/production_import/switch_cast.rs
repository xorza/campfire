use campfire_abilities::CastData;
use campfire_actions::{ActionKeys, ListHook, Targeting};
use campfire_codec::{TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_values::{Number, TagFilterData, TextId};
use serde::Serialize;

use crate::zero_hour::format::ini::damage_type::DamageType;
use crate::zero_hour::format::ini::death_type::DeathType;
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::types::damage_effect::DamageEffect;
use crate::zero_hour::types::weapon_switch::WeaponSwitch;

/// A `SWITCH_WEAPON` button's cast (09-zero-hour.md, A switch is an action): an instant action of
/// its unit on itself that ends the lock of each slot but its own, `purged`, and applies its own
/// slot's lock, `applied`, of no end, none for its type's starting slot, as `setWeaponLock`
/// replaces a permanent lock, each lock's modifier named after the tag it grants; or, of a demo
/// trap's detonation slot, one that kills its unit, as `DemoTrapUpdate::detonate` does, its
/// death weapons detonating (09-zero-hour.md, A demo trap is a defense that spends its
/// unit).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SwitchCast {
    Lock {
        purged: Vec<DeclaredName>,
        applied: Option<DeclaredName>,
    },
    Detonate,
}

impl SwitchCast {
    /// The cast of a switch to `slot` of a type of `switch`, by `names`' lock tags.
    pub(crate) fn of(switch: WeaponSwitch, slot: WeaponSlot, names: &RulesNames) -> Self {
        if switch.detonates() == Some(slot) {
            return Self::Detonate;
        }
        let others = switch.locked().filter(|&locked| locked != slot);
        Self::Lock {
            purged: others
                .map(|locked| names.weapon_lock(locked).clone())
                .collect(),
            applied: (slot != switch.start()).then(|| names.weapon_lock(slot).clone()),
        }
    }

    /// Its keys: no target, its name `message`, and the tags its unit must hold, `when`.
    pub(crate) fn keys(when: Option<TagFilterData>, message: &TextId) -> ActionKeys {
        ActionKeys {
            name: Some(message.clone()),
            when,
            ..ActionKeys::new(Targeting::None)
        }
    }

    /// Its table under `[actions]`, of `keys`: a cast's section, and its purges, then its lock,
    /// each on its unit, or its kill of its unit, by `HUGE_DAMAGE_AMOUNT` of `UNRESISTABLE`, as
    /// `Object::kill` deals its health of it past any armor.
    pub(crate) fn table(&self, keys: &ActionKeys) -> TomlTable {
        #[derive(Debug, Serialize)]
        #[serde(rename_all = "snake_case")]
        enum Effect<'a> {
            Purge { tag: &'a DeclaredName },
            Modifier { id: &'a DeclaredName },
        }
        #[derive(Debug, Serialize)]
        #[serde(untagged)]
        enum Listed<'a> {
            Effect(Effect<'a>),
            Damage(DamageEffect),
        }
        #[derive(Debug, Serialize)]
        struct OnResolve<'a> {
            #[serde(flatten)]
            effect: Listed<'a>,
            to: &'static str,
        }
        let effects: Vec<Listed<'_>> = match self {
            Self::Lock { purged, applied } => {
                let purges = purged.iter().map(|tag| Effect::Purge { tag });
                let lock = applied.iter().map(|id| Effect::Modifier { id });
                purges.chain(lock).map(Listed::Effect).collect()
            }
            Self::Detonate => {
                let amount = Number::from(DamageEffect::HUGE);
                let kill = DamageEffect::new(amount, DamageType::Unresistable, DeathType::Normal);
                vec![Listed::Damage(kill)]
            }
        };
        let on_resolve: Vec<OnResolve<'_>> = effects
            .into_iter()
            .map(|effect| OnResolve {
                effect,
                to: "source",
            })
            .collect();
        let mut table = keys.table(&CastData {});
        ListHook::OnResolve.insert(&mut table, TomlValue::of(&on_resolve));
        table
    }
}
