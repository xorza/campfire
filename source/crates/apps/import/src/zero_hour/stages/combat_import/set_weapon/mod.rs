use crate::zero_hour::format::ini::object_ini::fight_data::{PreferredKinds, WeaponSet};
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;
use crate::zero_hour::types::set_choice::{SetChoice, SetTest};

/// A weapon of a slot of a unit type's own weapon sets, and the test of its unit's set conditions
/// under which the sets the original chooses hold it there alike (09-zero-hour.md, The import
/// compiles the best match into tests): its action is one of its test, as one weapon may serve
/// one type's starting set and another's upgraded set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SetWeapon<'a> {
    pub(super) slot: WeaponSlot,
    pub(super) weapon: &'a str,
    pub(super) preferred: Option<PreferredKinds>,
    pub(super) locked: bool,
    pub(super) test: SetTest,
}

impl<'a> SetWeapon<'a> {
    /// The weapons of `sets`, among which `choice` chooses, slot by slot, each of the sets that
    /// hold it alike, of its preference and its lock, in the order of the sets that first hold it,
    /// once for each test of the fewest under which a chosen set holds it so: a slot's weapon
    /// every chosen set holds alike holds always, as a set replaces the whole set before it
    /// (`WeaponSet::updateWeaponSet`).
    pub(super) fn of(sets: &'a [WeaponSet], choice: &SetChoice) -> Vec<Self> {
        let mut weapons = Vec::new();
        for slot in WeaponSlot::ALL {
            let at = slot.index();
            let held = |set: &'a WeaponSet| {
                let weapon = set.weapons[at].as_deref()?;
                Some((weapon, set.preferred[at], set.locked[at]))
            };
            let mut seen = Vec::new();
            for (first, set) in sets.iter().enumerate() {
                let Some(alike) = held(set).filter(|_| choice.chooses(first)) else {
                    continue;
                };
                if seen.contains(&alike) {
                    continue;
                }
                seen.push(alike);
                let (weapon, preferred, locked) = alike;
                let tests = choice.tests(|chosen| held(&sets[chosen]) == Some(alike));
                weapons.extend(tests.into_iter().map(|test| Self {
                    slot,
                    weapon,
                    preferred,
                    locked,
                    test,
                }));
            }
        }
        weapons
    }
}

#[cfg(test)]
mod tests;
