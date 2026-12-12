use crate::zero_hour::format::ini::command_button_ini::ButtonCommand;
use crate::zero_hour::format::ini::object_ini::ini_demo_trap::IniDemoTrap;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::slot_lock::SlotLock;

/// The switch of a type whose panel switches its weapons (09-zero-hour.md, A lock is a tag of a
/// slot): the slot it starts on, its `LockWeaponCreate`'s, its demo trap's first mode's or
/// `PRIMARY`, and a lock tag of each other slot, which the type's weapons test, so a unit fires its
/// locked slot alone, as `WeaponSet::chooseBestWeaponForTarget` returns a locked weapon; and the
/// slot a switch to detonates its unit, a demo trap's (demolitions-and-mines.md, A demo trap is a
/// defense that spends its unit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WeaponSwitch {
    start: WeaponSlot,
    detonates: Option<WeaponSlot>,
}

impl WeaponSwitch {
    /// The switch of `object`, of `rules`: one whose own command set holds a `SWITCH_WEAPON`
    /// button of a slot, which starts on its `LockWeaponCreate`'s slot, on its demo trap's first
    /// mode's, as `DemoTrapUpdate::onObjectCreated` locks it, or on `PRIMARY` without either, as
    /// a unit of no lock fires its `PRIMARY` (`WeaponSet::chooseBestWeaponForTarget`); none for an
    /// object of no switch.
    pub(crate) fn of(object: &IniObject, rules: &ZeroHourRules) -> Option<Self> {
        let set = object.build().command_set.as_deref()?;
        let mut buttons = rules.sets.buttons(set)?;
        let switches = buttons.any(|(_, name)| {
            rules.buttons.get(name).is_some_and(|button| {
                button.command == ButtonCommand::SwitchWeapon && button.slot.is_some()
            })
        });
        let trap = object.demo_trap();
        switches.then(|| Self {
            start: (object.locked_slot())
                .or_else(|| trap.map(IniDemoTrap::first_mode))
                .unwrap_or(WeaponSlot::Primary),
            detonates: trap.map(|trap| trap.detonation),
        })
    }

    /// The slot a switch to detonates its unit, a demo trap's; none for a type of no trap.
    pub(crate) const fn detonates(self) -> Option<WeaponSlot> {
        self.detonates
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

#[cfg(test)]
mod tests;
