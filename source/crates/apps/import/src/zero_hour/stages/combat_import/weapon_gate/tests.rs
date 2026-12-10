use super::*;

#[test]
fn a_slot_whose_weapon_the_upgrade_set_keeps_serves_both_and_each_other_serves_its_set() {
    let set = |weapons: [Option<&str>; 3]| WeaponSet {
        weapons: weapons.map(|weapon| weapon.map(str::to_owned)),
        ..WeaponSet::default()
    };
    let starting = set([Some("Rifle"), Some("Pistol"), None]);
    let gated = |slot: usize, weapon, gate, set| GatedWeapon {
        slot: WeaponSlot::ALL[slot],
        weapon,
        gate,
        set,
    };
    // No upgrade set: each weapon serves both, of its slot, of the starting set.
    assert_eq!(
        WeaponGate::of(&starting, None),
        [
            gated(0, "Rifle", WeaponGate::Both, &starting),
            gated(1, "Pistol", WeaponGate::Both, &starting)
        ]
    );
    // The upgrade keeps the rifle, drops the pistol, and adds a tertiary flamer, of its own set.
    let upgrade = set([Some("Rifle"), None, Some("Flamer")]);
    assert_eq!(
        WeaponGate::of(&starting, Some(&upgrade)),
        [
            gated(0, "Rifle", WeaponGate::Both, &starting),
            gated(1, "Pistol", WeaponGate::Starting, &starting),
            gated(2, "Flamer", WeaponGate::Upgraded, &upgrade),
        ]
    );
    let suffixes =
        [WeaponGate::Both, WeaponGate::Starting, WeaponGate::Upgraded].map(WeaponGate::suffix);
    assert_eq!(suffixes, [None, Some("starting"), Some("upgraded")]);
    let names = RulesNames::default();
    assert_eq!(WeaponGate::Both.when(&names), None);
    assert_eq!(
        WeaponGate::Upgraded.when(&names),
        Some(names.weapon_upgraded.clone())
    );
}
