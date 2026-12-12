use campfire_abilities::CastData;
use campfire_actions::{ActionKeys, Targeting};
use campfire_codec::{TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_values::{TagFilterData, TextId};
use serde::Serialize;

use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::types::weapon_switch::WeaponSwitch;

/// A `SWITCH_WEAPON` button's cast (09-zero-hour.md, A switch is an action): an instant action of
/// its unit on itself that ends the lock of each slot but its own, `purged`, and applies its own
/// slot's lock, `applied`, of no end, none for its type's starting slot, as `setWeaponLock`
/// replaces a permanent lock. Each lock's modifier is named after the tag it grants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SwitchCast {
    purged: Vec<DeclaredName>,
    applied: Option<DeclaredName>,
}

impl SwitchCast {
    /// The cast of a switch to `slot` of a type of `switch`, by `names`' lock tags.
    pub(crate) fn of(switch: WeaponSwitch, slot: WeaponSlot, names: &RulesNames) -> Self {
        let others = switch.locked().filter(|&locked| locked != slot);
        Self {
            purged: others
                .map(|locked| names.weapon_lock(locked).clone())
                .collect(),
            applied: (slot != switch.start()).then(|| names.weapon_lock(slot).clone()),
        }
    }

    /// Its keys: no target, its name `message`, and the tags its unit must hold, `when`.
    pub(crate) fn keys(when: Option<TagFilterData>, message: &str) -> ActionKeys {
        ActionKeys {
            name: TextId::new(message),
            when,
            ..ActionKeys::new(Targeting::None)
        }
    }

    /// Its table under `[actions]`, of `keys`: a cast's section, and its purges, then its lock,
    /// each on its unit.
    pub(crate) fn table(&self, keys: &ActionKeys) -> TomlTable {
        #[derive(Debug, Serialize)]
        #[serde(rename_all = "snake_case")]
        enum Effect<'a> {
            Purge { tag: &'a DeclaredName },
            Modifier { id: &'a DeclaredName },
        }
        #[derive(Debug, Serialize)]
        struct OnResolve<'a> {
            #[serde(flatten)]
            effect: Effect<'a>,
            to: &'static str,
        }
        let purges = self.purged.iter().map(|tag| Effect::Purge { tag });
        let lock = self.applied.iter().map(|id| Effect::Modifier { id });
        let on_resolve: Vec<OnResolve<'_>> = purges
            .chain(lock)
            .map(|effect| OnResolve {
                effect,
                to: "source",
            })
            .collect();
        let mut table = keys.table(&CastData {});
        table.insert("on_resolve".to_owned(), TomlValue::of(&on_resolve));
        table
    }
}
