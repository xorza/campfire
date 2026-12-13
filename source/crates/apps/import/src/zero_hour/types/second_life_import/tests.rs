use campfire_combat::TaggedArmorData;
use campfire_values::{FilterData, TagFilterData};

use super::*;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::imported_type::ImportedType;

/// A Fire Base of a hive body, and a Battle Bus of an undead body, as the release game gives them,
/// of an armor set for each life; and an undead body that names no second life's most.
const OBJECTS: &str = "Object FireBase
  KindOf = STRUCTURE
  Body = HiveStructureBody ModuleTag_04
    MaxHealth = 1000.0
    InitialHealth = 1000.0
  End
  Geometry = BOX
  GeometryMajorRadius = 26.0
  GeometryMinorRadius = 26.0
End
Object BattleBus
  KindOf = VEHICLE
  ArmorSet
    Conditions = None
    Armor = BattleBusTruckArmor
  End
  ArmorSet
    Conditions = SECOND_LIFE
    Armor = BattleBusStructureArmorTough
  End
  ArmorSet
    Conditions = CRATE_UPGRADE_ONE SECOND_LIFE
    Armor = BattleBusStructureArmorToughPlusOne
  End
  Body = UndeadBody ModuleTag_02
    MaxHealth = 400.0
    InitialHealth = 400.0
    SecondLifeMaxHealth = 650.0
  End
End
Object PlainUndead
  KindOf = VEHICLE
  Body = UndeadBody ModuleTag_02
    MaxHealth = 400.0
  End
End
";

#[test]
fn a_hive_lives_as_a_structure_and_an_undead_body_lives_twice_by_a_shared_modifier() {
    let rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]))
    };
    let of = |name: &str| ImportedType::of(rules.objects.named(name).unwrap(), &rules);
    let [fire_base, bus] = ["FireBase", "BattleBus"].map(|name| of(name).unwrap());
    // The hive's 1,000 is its life, and it lives once.
    assert_eq!(
        (fire_base.life(), fire_base.second_life()),
        (Some(Num::int(1000)), None)
    );
    // The bus lives its 400, then 650, 250 more.
    assert_eq!(
        (bus.life(), bus.second_life()),
        (Some(Num::int(400)), Some(Num::int(250)))
    );
    // An undead body of no `SecondLifeMaxHealth` lives its second life at the module's 1, 399
    // below its first 400.
    assert_eq!(
        of("PlainUndead").unwrap().second_life(),
        Some(Num::int(-399))
    );
    // Its second life's armor holds in a second life of no crate's level; that of a crate's level
    // and a second life wherever a crate's level is, as a bus of the level alone matches it once
    // and the others never (09-zero-hour.md, The import compiles the best match into tests).
    let armors = bus.combat().unwrap().armors.clone().unwrap();
    let tags = |text: &str| TagFilterData::new(FilterData::parse(text).unwrap().tags);
    assert_eq!(
        armors,
        [
            TaggedArmorData {
                when: tags("all:!set_crate_upgrade_one:second_life"),
                armor: DeclaredName::new("battlebusstructurearmortough").unwrap(),
            },
            TaggedArmorData {
                when: tags("all:set_crate_upgrade_one"),
                armor: DeclaredName::new("battlebusstructurearmortoughplusone").unwrap(),
            }
        ]
    );
    // One modifier for each raise, adding it to the life stat and giving the tag; the bus's
    // second life names it, and dies through it by `UNRESISTABLE` damage alone.
    let mut modifiers = ModeModifiers::default();
    let raises = [Num::int(250), Num::int(250)];
    let lives = SecondLifeImport::of(raises, &rules.names, &mut modifiers).unwrap();
    let name = DeclaredName::new("second_life_1").unwrap();
    let raise = (rules.names.life_stat.clone(), Number::from(Num::int(250)));
    let life = ImportedModifier {
        tags: vec![rules.names.second_life.clone()],
        ..ImportedModifier::adding([raise])
    };
    assert_eq!(modifiers.iter().collect::<Vec<_>>(), [(&name, &life)]);
    assert_eq!(
        lives.data(Num::int(250)),
        SecondLifeData {
            modifier: name,
            lethal: vec![DeclaredName::new("unresistable").unwrap()],
        }
    );
}
