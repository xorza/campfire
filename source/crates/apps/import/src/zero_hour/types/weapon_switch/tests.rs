use campfire_values::TagFilterData;

use super::*;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::rules::rules_names::RulesNames;

/// A Ranger of a lock of its `SECONDARY` and a switch of its set, a Cannon of a switch and no
/// lock, a Rifleman of no switch, and a Trap whose switch names no slot.
const OBJECTS: &str = "Object Ranger
  CommandSet = RangerSet
  Behavior = LockWeaponCreate ModuleTag_01
    SlotToLock = SECONDARY
  End
End
Object Cannon
  CommandSet = CannonSet
End
Object Rifleman
  CommandSet = RiflemanSet
End
Object Trap
  CommandSet = TrapSet
End
";

#[test]
fn a_type_switches_by_a_button_of_its_set_from_its_locked_slot_or_its_primary() {
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules
        .sets
        .read(
            b"CommandSet RangerSet\n 1 = Switch\nEnd\nCommandSet CannonSet\n 3 = Switch\nEnd\n\
              CommandSet RiflemanSet\n 1 = Stop\nEnd\nCommandSet TrapSet\n 1 = Slotless\nEnd\n",
        )
        .unwrap();
    rules
        .buttons
        .read(
            b"CommandButton Switch\n Command = SWITCH_WEAPON\n WeaponSlot = PRIMARY\nEnd\n\
              CommandButton Stop\n Command = STOP\nEnd\n\
              CommandButton Slotless\n Command = SWITCH_WEAPON\nEnd\n",
        )
        .unwrap();
    let switch = |name: &str| WeaponSwitch::of(rules.objects.named(name).unwrap(), &rules);
    let ranger = switch("Ranger").unwrap();
    let cannon = switch("Cannon").unwrap();
    assert_eq!(ranger.start(), WeaponSlot::Secondary);
    assert_eq!(cannon.start(), WeaponSlot::Primary);
    assert_eq!([switch("Rifleman"), switch("Trap")], [None, None]);
    // Its locks are each slot but its start's; a weapon of its start fires while it holds none
    // of them, another while it holds its slot's.
    assert_eq!(
        ranger.locked().collect::<Vec<_>>(),
        [WeaponSlot::Primary, WeaponSlot::Tertiary]
    );
    let names = RulesNames::default();
    let lock = |switch: WeaponSwitch, slot| {
        let lock = switch.lock(slot);
        let tags = TagFilterData::new(lock.tags(&names)).filter().to_string();
        let mut codes = String::new();
        lock.push_codes(&mut codes);
        (lock.holds_at_start(), tags, codes)
    };
    assert_eq!(
        lock(ranger, WeaponSlot::Secondary),
        (
            true,
            "all:!weapon_lock_primary:!weapon_lock_tertiary".to_owned(),
            "_nlp_nlt".to_owned()
        )
    );
    assert_eq!(
        lock(cannon, WeaponSlot::Tertiary),
        (
            false,
            "all:weapon_lock_tertiary".to_owned(),
            "_lt".to_owned()
        )
    );
    // An assist that locks the secondary fires it while its lock is held, and each other slot
    // while it is not.
    let assisted = |slot| {
        let lock = SlotLock::assisting(WeaponSlot::Secondary, slot);
        let tags = TagFilterData::new(lock.tags(&names)).filter().to_string();
        let mut codes = String::new();
        lock.push_codes(&mut codes);
        (lock.holds_at_start(), tags, codes)
    };
    assert_eq!(
        assisted(WeaponSlot::Secondary),
        (
            false,
            "all:weapon_lock_secondary".to_owned(),
            "_ls".to_owned()
        )
    );
    for slot in [WeaponSlot::Primary, WeaponSlot::Tertiary] {
        assert_eq!(
            assisted(slot),
            (
                true,
                "all:!weapon_lock_secondary".to_owned(),
                "_nls".to_owned()
            )
        );
    }
}
