use campfire_values::FilterTag;

use crate::zero_hour::format::ini::command_button_ini::ButtonCommand;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;

/// The switch of a type whose panel switches its weapons (09-zero-hour.md, A lock is a tag of a
/// slot): the slot it starts on, its `LockWeaponCreate`'s or `PRIMARY`, and a lock tag of each
/// other slot, which the type's weapons test, so a unit fires its locked slot alone, as
/// `WeaponSet::chooseBestWeaponForTarget` returns a locked weapon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WeaponSwitch {
    start: WeaponSlot,
}

/// The lock a weapon of a switched type fires under: its type's starting slot, while it holds
/// the tag of no other slot's lock, or another slot, while it holds that slot's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SlotLock {
    Start(WeaponSlot),
    Locked(WeaponSlot),
}

impl WeaponSwitch {
    /// The switch of `object`, of `rules`: one whose own command set holds a `SWITCH_WEAPON`
    /// button of a slot, which starts on its `LockWeaponCreate`'s slot, or on `PRIMARY` without
    /// one, as a unit of no lock fires its `PRIMARY` (`WeaponSet::chooseBestWeaponForTarget`);
    /// none for an object of no switch.
    pub(crate) fn of(object: &IniObject, rules: &ZeroHourRules) -> Option<Self> {
        let set = object.build().command_set.as_deref()?;
        let mut buttons = rules.sets.buttons(set)?;
        let switches = buttons.any(|(_, name)| {
            rules.buttons.get(name).is_some_and(|button| {
                button.command == ButtonCommand::SwitchWeapon && button.slot.is_some()
            })
        });
        switches.then(|| Self {
            start: object.locked_slot().unwrap_or(WeaponSlot::Primary),
        })
    }

    /// The slot it starts on.
    pub(crate) const fn start(self) -> WeaponSlot {
        self.start
    }

    /// The lock a weapon of `slot` fires under.
    pub(crate) fn lock(self, slot: WeaponSlot) -> SlotLock {
        if slot == self.start {
            SlotLock::Start(slot)
        } else {
            SlotLock::Locked(slot)
        }
    }

    /// The slots it locks by a tag: each but the one it starts on.
    pub(crate) fn locked(self) -> impl Iterator<Item = WeaponSlot> {
        WeaponSlot::ALL
            .into_iter()
            .filter(move |&slot| slot != self.start)
    }
}

impl SlotLock {
    /// Whether a weapon of it fires as its unit starts, before any switch: one of its starting
    /// slot.
    pub(crate) const fn holds_at_start(self) -> bool {
        matches!(self, Self::Start(_))
    }

    /// The test of a unit's tags it is, by `names`' lock tags: none of another slot's lock for its
    /// starting slot, and its slot's lock for another, in the order of the slots.
    pub(crate) fn tags(self, names: &RulesNames) -> impl Iterator<Item = FilterTag> {
        self.terms().map(|(slot, negated)| FilterTag {
            name: names.weapon_lock(slot).clone(),
            negated,
        })
    }

    /// Pushes to `suffix` a code of each of its terms, in the order of the slots: `_l` and the
    /// slot's letter, `p`, `s` or `t`, with `n` before `l` for a lock its unit must not hold, as
    /// `_nls_nlt` for a starting `PRIMARY`.
    pub(crate) fn push_codes(self, suffix: &mut String) {
        for (slot, negated) in self.terms() {
            suffix.push('_');
            if negated {
                suffix.push('n');
            }
            suffix.push('l');
            suffix.push(match slot {
                WeaponSlot::Primary => 'p',
                WeaponSlot::Secondary => 's',
                WeaponSlot::Tertiary => 't',
            });
        }
    }

    /// Its terms: each slot whose lock it tests, and whether its unit must not hold the lock.
    fn terms(self) -> impl Iterator<Item = (WeaponSlot, bool)> {
        WeaponSlot::ALL
            .into_iter()
            .filter_map(move |slot| match self {
                Self::Start(start) => (slot != start).then_some((slot, true)),
                Self::Locked(locked) => (slot == locked).then_some((slot, false)),
            })
    }
}

#[cfg(test)]
mod tests;
