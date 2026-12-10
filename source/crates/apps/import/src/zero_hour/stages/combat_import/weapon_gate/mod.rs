use campfire_values::TagFilterData;

use crate::zero_hour::format::ini::object_ini::fight_data::WeaponSet;
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;
use crate::zero_hour::rules::rules_names::RulesNames;

/// Which of its unit's weapon sets a weapon of a slot serves, as the tag of `PLAYER_UPGRADE`
/// chooses between them (04-capabilities/actions.md, An action may need tags): each weapon's action
/// is one of its gate, as one weapon may serve one type's starting set and another's upgrade set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WeaponGate {
    /// Both sets, or the starting set of a type of no upgrade set.
    Both,
    /// The starting set alone, while its unit lacks the tag.
    Starting,
    /// The upgrade set alone, while its unit holds the tag.
    Upgraded,
}

/// A weapon of a slot, by the slot's place, from 0 for `PRIMARY`, its gate, and the set it is of,
/// the starting set for both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct GatedWeapon<'a> {
    pub(super) slot: WeaponSlot,
    pub(super) weapon: &'a str,
    pub(super) gate: WeaponGate,
    pub(super) set: &'a WeaponSet,
}

impl WeaponGate {
    /// The weapons of the starting set `starting` and of the upgrade set `upgrade`, slot by slot,
    /// each with its gate: a slot's weapon both sets hold alike serves both, and otherwise each
    /// set's weapon serves its own set, the starting set's first, as an upgrade set replaces the
    /// whole set it upgrades (`WeaponSet::updateWeaponSet`).
    pub(super) fn of<'a>(
        starting: &'a WeaponSet,
        upgrade: Option<&'a WeaponSet>,
    ) -> Vec<GatedWeapon<'a>> {
        let mut gated = Vec::with_capacity(2 * starting.weapons.len());
        for (slot, held) in WeaponSlot::ALL.into_iter().zip(&starting.weapons) {
            let held = held.as_deref();
            let mut serve = |weapon: Option<&'a str>, gate, set| {
                gated.extend(weapon.map(|weapon| GatedWeapon {
                    slot,
                    weapon,
                    gate,
                    set,
                }));
            };
            let Some(upgrade) = upgrade else {
                serve(held, Self::Both, starting);
                continue;
            };
            let upgraded = upgrade.weapons[slot.index()].as_deref();
            if held == upgraded {
                serve(held, Self::Both, starting);
            } else {
                serve(held, Self::Starting, starting);
                serve(upgraded, Self::Upgraded, upgrade);
            }
        }
        gated
    }

    /// What the action of a weapon that serves it takes after the weapon's name: nothing for both
    /// sets, else `starting` or `upgraded`.
    pub(super) const fn suffix(self) -> Option<&'static str> {
        match self {
            Self::Both => None,
            Self::Starting => Some("starting"),
            Self::Upgraded => Some("upgraded"),
        }
    }

    /// The test of its unit's tags its action takes, of `names`' tag of the weapon set's
    /// `PLAYER_UPGRADE`: none for both sets.
    pub(super) fn when(self, names: &RulesNames) -> Option<TagFilterData> {
        match self {
            Self::Both => None,
            Self::Starting => Some(names.weapon_unupgraded.clone()),
            Self::Upgraded => Some(names.weapon_upgraded.clone()),
        }
    }
}

#[cfg(test)]
mod tests;
