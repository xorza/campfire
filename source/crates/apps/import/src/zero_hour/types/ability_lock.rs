use crate::zero_hour::format::ini::command_button_ini::ButtonCommand;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::slot_lock::SlotLock;
use crate::zero_hour::types::weapon_switch::WeaponSwitch;

/// The slot a special ability of a type's panel locks while its unit attacks the ability's
/// target, as `SpecialAbilityUpdate::triggerAbilityEffect` locks the Missile Defender's
/// `SECONDARY_WEAPON` (09-zero-hour.md, A laser lock is an assist of the unit's
/// own), or that an `Attack` its power's list orders locks, as `AttackNugget::create` locks the
/// Scud Storm's `PRIMARY` (09-zero-hour.md, The Scud Storm is an attack its power orders), or
/// that a `FIRE_WEAPON` button at a point locks, as `CommandButton`'s fire locks the Dragon Tank's
/// `SECONDARY` (09-zero-hour.md, A fire at a point is an attack its button orders): held by its
/// slot's lock tag, as an assist's (09-zero-hour.md, A lock is a tag of a slot).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AbilityLock {
    slot: WeaponSlot,
}

impl AbilityLock {
    /// The lock of `object`, of `rules`: of the first button of its own command set that is a
    /// `SPECIAL_POWER` whose power its own `SpecialAbilityUpdate` runs, or its own
    /// `OCLSpecialPower` orders an attack of, or a `FIRE_WEAPON` at a point of no weapon that
    /// clears mines, and locks a slot that a weapon set of its own fills, each by a weapon the
    /// game defines; none for an object of none, or whose switch or assist locks its slots.
    pub(crate) fn of(object: &IniObject, rules: &ZeroHourRules) -> Option<Self> {
        if object.assist().is_some() || WeaponSwitch::of(object, rules).is_some() {
            return None;
        }
        let set = object.build().command_set.as_deref()?;
        let mut buttons = rules.sets.buttons(set)?;
        let slot = buttons.find_map(|(_, name)| {
            let button = rules.buttons.get(name)?;
            match button.command {
                ButtonCommand::SpecialPower => {
                    let power = button.power.as_deref()?;
                    if object.special_ability(power).is_some() {
                        rules.powers.named(power)?.kind.locked()
                    } else {
                        let mut modules = object.powers().ocl.iter();
                        let module =
                            modules.find(|module| module.power.as_deref() == Some(power))?;
                        Some(module.attack(&rules.creation_lists)?.slot)
                    }
                }
                ButtonCommand::FireWeapon
                    if button.options.point && !button.options.clears_mines =>
                {
                    button.slot
                }
                _ => None,
            }
        })?;
        let sets = object.fight().weapon_sets.iter();
        let mut weapons = sets
            .filter_map(|set| set.weapons[slot.index()].as_deref())
            .peekable();
        let filled = weapons.peek().is_some();
        let defined = weapons.all(|weapon| rules.weapons.get(weapon).is_some());
        (filled && defined).then_some(Self { slot })
    }

    /// The slot it locks.
    pub(crate) const fn slot(self) -> WeaponSlot {
        self.slot
    }

    /// The lock a weapon of `slot` fires under: its own slot's alone while the ability's target
    /// lasts, as an assist's.
    pub(crate) fn lock(self, slot: WeaponSlot) -> SlotLock {
        SlotLock::assisting(self.slot, slot)
    }
}
