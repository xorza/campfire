use std::num::NonZeroU32;

use super::*;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::import_names::ImportNames;

/// A hero of 1, a general of 0, which is none, a superweapon and its hole of the restriction and one link key, and a soldier of
/// none.
const OBJECTS: &str = "Object Hero
  MaxSimultaneousOfType = 1
End
Object Scud
  MaxSimultaneousOfType = DeterminedBySuperweaponRestriction
  MaxSimultaneousLinkKey = Superweapon
End
Object Hole
  MaxSimultaneousOfType = determinedbysuperweaponrestriction
  MaxSimultaneousLinkKey = Superweapon
End
Object General
  MaxSimultaneousOfType = 0
End
Object Soldier
End
";

/// The limits of `objects`, and each type's key in their order.
fn limits(objects: &str) -> Result<(LimitImport, Vec<Option<String>>), ZeroHourError> {
    let rules = ZeroHourRules::of_objects(ObjectIni::of(&[objects]));
    let mut names = ImportNames::default();
    for object in ["Hero", "General", "Scud", "Hole", "Soldier"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let names = names.into_production().into_projectiles();
    let mut stores = Stores::default();
    let import = LimitImport::of(&names, &mut stores)?;
    let keys = ["hero", "general", "scud", "hole", "soldier"].map(|name| {
        let added = stores.additions.get(&DeclaredName::new(name).unwrap())?;
        added
            .limit
            .as_ref()
            .map(|TypeLimitData(key)| key.as_str().to_owned())
    });
    Ok((import, keys.into()))
}

#[test]
fn a_type_is_limited_alone_or_by_its_link_key_whose_objects_give_it_one_count() {
    let (import, keys) = limits(OBJECTS).unwrap();
    let name = |name| DeclaredName::new(name).unwrap();
    let expected = BTreeMap::from([
        (name("hero"), LimitData::Count(NonZeroU32::MIN)),
        (
            name("superweapon"),
            LimitData::Option(name("superweapon_limit")),
        ),
    ]);
    assert_eq!(import.limits, expected);
    let key = |key: &str| Some(key.to_owned());
    assert_eq!(
        keys,
        [
            key("hero"),
            None,
            key("superweapon"),
            key("superweapon"),
            None
        ]
    );
    assert!(import.optioned());
    // A key of a count alone offers no option.
    let objects = OBJECTS.replacen(
        "MaxSimultaneousOfType = DeterminedBySuperweaponRestriction\n  MaxSimultaneousLinkKey = Superweapon\n",
        "",
        1,
    );
    let objects = objects.replacen(
        "MaxSimultaneousOfType = determinedbysuperweaponrestriction\n  MaxSimultaneousLinkKey = Superweapon\n",
        "",
        1,
    );
    let (import, _) = limits(&objects).unwrap();
    assert!(!import.optioned());
    // A hole of a count of 1, or of no limit, under the superweapons' key gives it two.
    for hole in ["MaxSimultaneousOfType = 1\n", ""] {
        let objects = OBJECTS.replacen(
            "MaxSimultaneousOfType = determinedbysuperweaponrestriction\n",
            hole,
            1,
        );
        let refused = limits(&objects).map(|_| ());
        assert!(matches!(refused, Err(ZeroHourError::Limit(key)) if key.as_str() == "superweapon"));
    }
}
