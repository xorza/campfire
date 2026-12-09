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
        tag: DeclaredName::new("upgrade_bunker").unwrap(),
    };
    let names = RulesNames::default();
    let gated = WeaponForm::Gated;
    let key = |form, preferred| WeaponKey::new("Gun", form, preferred);
    let id = |key: WeaponKey<'_>| key.id().unwrap().as_str().to_owned();
    let prefers = |key: WeaponKey<'_>| {
        let prefers = key.prefers(&names);
        prefers.map(|prefers| prefers.filter().to_string())
    };
    // No preference: the gate's or the carrier's name alone, as before a preference named.
    let both = key(gated(WeaponGate::Both), None);
    assert_eq!(both.base().unwrap().as_str(), "weapon_gun");
    assert_eq!(id(both), "weapon_gun");
    assert_eq!((both.when(&names), prefers(both)), (None, None));
    let starting = key(gated(WeaponGate::Starting), None);
    assert_eq!(id(starting), "weapon_gun_starting");
    assert_eq!(starting.when(&names), Some(names.weapon_unupgraded.clone()));
    let upgraded = key(gated(WeaponGate::Upgraded), None);
    assert_eq!(id(upgraded), "weapon_gun_upgraded");
    assert_eq!(upgraded.when(&names), Some(names.weapon_upgraded.clone()));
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
        (
            gated(WeaponGate::Both),
            infantry,
            "weapon_gun_vs_i",
            "infantry",
        ),
        (
            gated(WeaponGate::Upgraded),
            air,
            "weapon_gun_upgraded_vs_a",
            "aircraft",
        ),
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
        assert_eq!(key(gated(WeaponGate::Both), Some(none)), both, "{none:?}");
    }
    assert_ne!(key(gated(WeaponGate::Both), infantry), both);

    // `weapon_` and a name of 57 bytes are the 64 a name holds: a byte more, or a suffix, is
    // a long name.
    let fits = "w".repeat(DeclaredName::MAX_LEN - "weapon_".len());
    let longer = format!("{fits}w");
    let long = |weapon, form, preferred| WeaponKey::new(weapon, form, preferred).id();
    assert_eq!(
        long(&fits, gated(WeaponGate::Both), None).unwrap().as_str(),
        format!("weapon_{fits}")
    );
    let refused = Err(WeaponDropCause::LongName);
    assert_eq!(long(&longer, gated(WeaponGate::Both), None), refused);
    assert_eq!(long(&fits, gated(WeaponGate::Upgraded), None), refused);
    assert_eq!(long(&fits, gated(WeaponGate::Both), infantry), refused);
    let base = WeaponKey::new(&longer, gated(WeaponGate::Both), None).base();
    assert_eq!(base, refused);
}
