use crate::zero_hour::format::ini::object_ini::set_condition::{SetCondition, SetConditions};

use super::*;

#[test]
fn a_slots_weapon_holds_where_the_chosen_sets_hold_it_alike() {
    let set = |conditions: &[SetCondition], weapons: [Option<&str>; 3]| WeaponSet {
        conditions: SetConditions::of(conditions.iter().copied()),
        weapons: weapons.map(|weapon| weapon.map(str::to_owned)),
        ..WeaponSet::default()
    };
    let upgrade = SetCondition::PlayerUpgrade;
    let weapon = |slot: usize, weapon, held: &[SetCondition], lacked: &[SetCondition]| SetWeapon {
        slot: WeaponSlot::ALL[slot],
        weapon,
        preferred: None,
        locked: false,
        test: SetTest {
            held: SetConditions::of(held.iter().copied()),
            lacked: SetConditions::of(lacked.iter().copied()),
        },
    };
    // One set: each weapon holds always, of its slot.
    let one = [set(&[], [Some("Rifle"), Some("Pistol"), None])];
    let choice = |sets: &[WeaponSet]| {
        let conditions: Vec<SetConditions> = sets.iter().map(|set| set.conditions).collect();
        SetChoice::of(&conditions).unwrap()
    };
    assert_eq!(
        SetWeapon::of(&one, &choice(&one)),
        [weapon(0, "Rifle", &[], &[]), weapon(1, "Pistol", &[], &[])]
    );
    // The upgrade's set keeps the rifle, drops the pistol and adds a flamer; a set of the
    // crate's first level and the upgrade, which serves a unit of either, holds a cannon
    // alone. The rifle holds for no crate; the pistol for neither; the flamer for the upgrade
    // and no crate, as a unit of both takes the last set; the cannon for the crate.
    let sets = [
        set(&[], [Some("Rifle"), Some("Pistol"), None]),
        set(&[upgrade], [Some("Rifle"), None, Some("Flamer")]),
        set(
            &[SetCondition::CrateUpgradeOne, upgrade],
            [Some("Cannon"), None, None],
        ),
    ];
    let crate_one = SetCondition::CrateUpgradeOne;
    assert_eq!(
        SetWeapon::of(&sets, &choice(&sets)),
        [
            weapon(0, "Rifle", &[], &[crate_one]),
            weapon(0, "Cannon", &[crate_one], &[]),
            weapon(1, "Pistol", &[], &[upgrade, crate_one]),
            weapon(2, "Flamer", &[upgrade], &[crate_one]),
        ]
    );
}
