use crate::zero_hour::format::ini::object_ini::set_condition::{SetCondition, SetConditions};
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;

use super::*;

/// A key's id is its weapon's name, then its form's suffix, then its preference's, and its
/// filters are its form's and its preference's.
#[test]
fn a_keys_id_holds_its_weapon_its_form_and_its_preference() {
    let kinds = |infantry, vehicle, structure, aircraft, other| PreferredKinds {
        infantry,
        vehicle,
        structure,
        aircraft,
        other,
    };
    let carried = CarriedWeapons {
        by: DeclaredName::new("bunker").unwrap(),
        tag: Some(DeclaredName::new("upgrade_bunker").unwrap()),
    };
    let names = RulesNames::default();
    let own = |held, lacked, lock| WeaponForm::Own {
        test: SetTest { held, lacked },
        lock,
        armed: None,
    };
    let none = SetConditions::NONE;
    let always = own(none, none, None);
    let upgrade = SetConditions::of([SetCondition::PlayerUpgrade]);
    let starting_test = own(none, upgrade, None);
    let upgraded_test = own(upgrade, none, None);
    let key = |form, preferred| WeaponKey::new("Gun", form, preferred);
    let id = |key: WeaponKey<'_>| key.id().unwrap().as_str().to_owned();
    let tags = |when: Option<TagFilterData>| when.map(|when| when.filter().to_string());
    let prefers = |key: WeaponKey<'_>| {
        let prefers = key.prefers(&names);
        prefers.map(|prefers| prefers.filter().to_string())
    };
    // No preference: the test's suffix or the carrier's name alone, as before a preference
    // named.
    let both = key(always, None);
    assert_eq!(both.base().unwrap().as_str(), "weapon_gun");
    assert_eq!(id(both), "weapon_gun");
    assert_eq!((both.when(&names), prefers(both)), (None, None));
    let starting = key(starting_test, None);
    assert_eq!(id(starting), "weapon_gun_if_nu");
    assert_eq!(
        tags(starting.when(&names)),
        Some("all:!weapon_upgrade".to_owned())
    );
    let upgraded = key(upgraded_test, None);
    assert_eq!(id(upgraded), "weapon_gun_if_u");
    assert_eq!(
        tags(upgraded.when(&names)),
        Some("all:weapon_upgrade".to_owned())
    );
    // A switched type's weapon: of its starting slot while it holds no other slot's lock, of
    // another while it holds that slot's, after its set test's terms.
    let started = key(
        own(none, none, Some(SlotLock::Start(WeaponSlot::Primary))),
        None,
    );
    assert_eq!(id(started), "weapon_gun_if_nls_nlt");
    assert_eq!(
        tags(started.when(&names)),
        Some("all:!weapon_lock_secondary:!weapon_lock_tertiary".to_owned())
    );
    let locked = own(upgrade, none, Some(SlotLock::Locked(WeaponSlot::Secondary)));
    let locked = key(locked, None);
    assert_eq!(id(locked), "weapon_gun_if_u_ls");
    assert_eq!(
        tags(locked.when(&names)),
        Some("all:weapon_upgrade:weapon_lock_secondary".to_owned())
    );
    // A weapon a tag arms: the tag's name after the lock's codes, its test after the lock's.
    let bombardment = DeclaredName::new("plan_bombardment").unwrap();
    let armed = |test: SetTest, lock| WeaponForm::Own {
        test,
        lock,
        armed: Some(&bombardment),
    };
    let lone = key(
        armed(
            SetTest {
                held: none,
                lacked: none,
            },
            None,
        ),
        None,
    );
    assert_eq!(id(lone), "weapon_gun_if_plan_bombardment");
    assert_eq!(
        tags(lone.when(&names)),
        Some("all:plan_bombardment".to_owned())
    );
    let test = SetTest {
        held: upgrade,
        lacked: none,
    };
    let behind = key(
        armed(test, Some(SlotLock::Locked(WeaponSlot::Secondary))),
        None,
    );
    assert_eq!(id(behind), "weapon_gun_if_u_ls_plan_bombardment");
    assert_eq!(
        tags(behind.when(&names)),
        Some("all:weapon_upgrade:weapon_lock_secondary:plan_bombardment".to_owned())
    );
    // A holder's need of a clear line follows its form's suffix and comes before its preference's.
    let cleared = key(upgraded_test, Some(kinds(true, false, false, false, false))).cleared();
    assert_eq!(id(cleared), "weapon_gun_if_u_clear_vs_i");
    assert!(cleared.needs_clear_line());
    assert!(!upgraded.needs_clear_line());
    let held = key(WeaponForm::Carried(&carried), None);
    assert_eq!(id(held), "weapon_gun_bunker");
    let when = held.when(&names).unwrap();
    assert_eq!(when.filter().to_string(), "all:upgrade_bunker");
    // A preference: a letter for each kind, in the order of infantry, vehicle, structure
    // and aircraft, after the form's suffix.
    let infantry = Some(kinds(true, false, false, false, false));
    let every = Some(kinds(true, true, true, true, false));
    let air = Some(kinds(false, false, false, true, false));
    for (form, preferred, named, filter) in [
        (always, infantry, "weapon_gun_vs_i", "infantry"),
        (upgraded_test, air, "weapon_gun_if_u_vs_a", "aircraft"),
        (
            WeaponForm::Carried(&carried),
            every,
            "weapon_gun_bunker_vs_ivsa",
            "infantry:vehicle:structure:aircraft",
        ),
    ] {
        let key = key(form, preferred);
        assert_eq!(id(key), named);
        assert_eq!(prefers(key), Some(format!("all:{filter}")));
        assert_eq!(key.base().unwrap().as_str(), "weapon_gun");
    }
    // A line of no kind, and one of a kind of no tag, prefer nothing, as no line does.
    for none in [
        kinds(false, false, false, false, false),
        kinds(false, false, false, false, true),
        kinds(true, false, false, false, true),
    ] {
        assert_eq!(key(always, Some(none)), both, "{none:?}");
    }
    assert_ne!(key(always, infantry), both);

    // `weapon_` and a name of 57 bytes are the 64 a name holds: a byte more, or a suffix, is
    // a long name.
    let fits = "w".repeat(DeclaredName::MAX_LEN - "weapon_".len());
    let longer = format!("{fits}w");
    let long = |weapon, form, preferred| WeaponKey::new(weapon, form, preferred).id();
    assert_eq!(
        long(&fits, always, None).unwrap().as_str(),
        format!("weapon_{fits}")
    );
    let refused = Err(WeaponDropCause::LongName);
    assert_eq!(long(&longer, always, None), refused);
    assert_eq!(long(&fits, upgraded_test, None), refused);
    assert_eq!(long(&fits, always, infantry), refused);
    let base = WeaponKey::new(&longer, always, None).base();
    assert_eq!(base, refused);
}
