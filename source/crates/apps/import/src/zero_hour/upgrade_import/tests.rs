use super::*;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::import_names::ImportNames;

#[test]
fn a_module_converts_by_its_triggers_effect_and_life_change_or_drops_by_the_first_it_fails() {
    // A list that makes a bunker of a transport inside its object, and one that makes it beside.
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[
            "Object Bunker\n KindOf = PORTABLE_STRUCTURE\n Behavior = TransportContain M\n  Slots = 5\n End\nEnd\n",
            "Object Plain\nEnd\nObject Plant\n EnergyBonus = 8\nEnd\n",
            "Object Center\n Behavior = GrantUpgradeCreate M\n  UpgradeToGrant = Upgrade_A\n End\nEnd\n",
        ]))
    };
    rules
        .upgrades
        .read(b"Upgrade Upgrade_A\nEnd\nUpgrade Upgrade_B\nEnd\n")
        .unwrap();
    rules
        .creation_lists
        .read(
            b"ObjectCreationList OCL_In\n CreateObject\n  ObjectNames = Bunker\n  \
              ContainInsideSourceObject = Yes\n End\nEnd\n\
              ObjectCreationList OCL_Out\n CreateObject\n  ObjectNames = Bunker\n End\nEnd\n",
        )
        .unwrap();
    let object = |name: &str| rules.objects.object(name.as_bytes()).unwrap();
    let (plain, plant, center) = (object("Plain"), object("Plant"), object("Center"));
    let bonuses = BTreeMap::new();
    let sources = ModuleSources {
        rules: &rules,
        bonuses: &bonuses,
    };
    let module = |effect, triggers: &[&str]| IniUpgradeModule {
        effect,
        triggers: triggers.iter().map(|&name| name.to_owned()).collect(),
        conflicts: vec!["Upgrade_B".to_owned(), "Upgrade_None".to_owned()],
        all: false,
    };
    let life = |add, change| UpgradeEffect::MaxHealth { add, change };
    let mut import = UpgradeImport::default();
    let mut convert = |module| import.module(sources, plain, &module, &[]);
    // 50 more life by A, unless B; a conflict no file defines goes.
    let entry = convert(module(
        life(50.0, HealthChange::AddCurrentToo),
        &["Upgrade_A"],
    ));
    let declared = |name: &str| DeclaredName::new(name).unwrap();
    assert_eq!(
        entry,
        Ok(UpgradeData {
            triggers: vec![declared("upgrade_a")],
            all: false,
            conflicts: vec![declared("upgrade_b")],
            when: None,
            modifier: declared("upgrade_a_life_50"),
        })
    );
    // No trigger, or one no file defines; a change that is not the engine's; a life of a
    // fraction, of none, or below none.
    for (effect, triggers, cause) in [
        (UpgradeEffect::Armor, &[][..], UpgradeDropCause::NoUpgrade),
        (
            UpgradeEffect::Armor,
            &["Upgrade_A", "Upgrade_C"][..],
            UpgradeDropCause::NoUpgrade,
        ),
        (
            life(50.0, HealthChange::FullyHeal),
            &["Upgrade_A"][..],
            UpgradeDropCause::HealthChange,
        ),
        (
            life(12.5, HealthChange::AddCurrentToo),
            &["Upgrade_A"][..],
            UpgradeDropCause::BadNumber,
        ),
        (
            life(0.0, HealthChange::AddCurrentToo),
            &["Upgrade_A"][..],
            UpgradeDropCause::BadNumber,
        ),
        (
            life(-25.0, HealthChange::AddCurrentToo),
            &["Upgrade_A"][..],
            UpgradeDropCause::BadNumber,
        ),
        (
            UpgradeEffect::Other("StealthUpgrade".to_owned()),
            &["Upgrade_A"][..],
            UpgradeDropCause::Effect,
        ),
        (
            UpgradeEffect::ModelCondition { flag: None },
            &["Upgrade_A"][..],
            UpgradeDropCause::NoCondition,
        ),
        (
            UpgradeEffect::CommandSet {
                set: None,
                alt: None,
            },
            &["Upgrade_A"][..],
            UpgradeDropCause::Effect,
        ),
        // A list that makes no transport inside its object.
        (
            UpgradeEffect::ObjectCreation {
                list: Some("OCL_Out".to_owned()),
            },
            &["Upgrade_A"][..],
            UpgradeDropCause::Effect,
        ),
    ] {
        assert_eq!(
            convert(module(effect, triggers)),
            Err(cause),
            "{triggers:?}"
        );
    }
    // A second life of A's on a type that holds the first adds on its own, of a name of its own;
    // a third takes the next.
    let mut held = vec![entry.unwrap()];
    let again = module(life(50.0, HealthChange::AddCurrentToo), &["Upgrade_A"]);
    for name in ["upgrade_a_life_50_2", "upgrade_a_life_50_3"] {
        let next = import.module(sources, plain, &again, &held).unwrap();
        assert_eq!(next.modifier, declared(name));
        held.push(next);
    }
    // An armor of A's twice is one flag, of one modifier.
    let armor = module(UpgradeEffect::Armor, &["Upgrade_A"]);
    let held = [import.module(sources, plain, &armor, &[]).unwrap()];
    let twice = import.module(sources, plain, &armor, &held).unwrap();
    assert_eq!(twice.modifier, held[0].modifier);
    // A power plant's rods, a model condition and sub-objects each give the tag its look tests:
    // the condition's, or for sub-objects, which set none, one of the first trigger's; a radar
    // gives the tag the minimap shows by.
    let sub_objects = UpgradeEffect::SubObjects {
        show: vec!["Rods".to_owned()],
        hide: Vec::new(),
    };
    for (effect, modifier, tag) in [
        (
            UpgradeEffect::PowerPlant,
            "upgrade_a_power",
            "power_plant_upgraded",
        ),
        (
            UpgradeEffect::ModelCondition {
                flag: Some("user_1".to_owned()),
            },
            "upgrade_a_user_1",
            "user_1",
        ),
        (sub_objects, "upgrade_a_subobjects", "upgrade_a_subobjects"),
        (
            UpgradeEffect::CommandSet {
                set: Some("BunkerSet".to_owned()),
                alt: None,
            },
            "upgrade_a_commandset",
            "upgrade_a_commandset",
        ),
    ] {
        let looked = module(effect, &["Upgrade_A"]);
        assert_eq!(upgrade_tag::of(&looked), Ok(Some(declared(tag))));
        let entry = import.module(sources, plain, &looked, &[]).unwrap();
        assert_eq!(entry.modifier, declared(modifier));
        assert_eq!(
            import.effects[&entry.modifier],
            EffectModifier::tagged(&declared(tag))
        );
    }
    // A bunker made inside its object gives the tag that opens the object's entry, the first
    // trigger's suffixed `created` (04-capabilities/interaction.md, A bunker is an entry a tag
    // opens).
    let bunker = module(
        UpgradeEffect::ObjectCreation {
            list: Some("OCL_In".to_owned()),
        },
        &["Upgrade_A"],
    );
    let entry = import.module(sources, plain, &bunker, &[]).unwrap();
    assert_eq!(entry.modifier, declared("upgrade_a_created"));
    assert_eq!(
        import.effects[&entry.modifier],
        EffectModifier::tagged(&declared("upgrade_a_created"))
    );
    // Passengers that fire by an upgrade fire while their container holds the first trigger's
    // tag suffixed `fire` (04-capabilities/interaction.md, A rider's fire follows its container's
    // tags).
    let fire = module(UpgradeEffect::PassengersFire, &["Upgrade_A"]);
    let entry = import.module(sources, plain, &fire, &[]).unwrap();
    assert_eq!(entry.modifier, declared("upgrade_a_fire"));
    assert_eq!(
        import.effects[&entry.modifier],
        EffectModifier::tagged(&declared("upgrade_a_fire"))
    );
    // The rods of an object of an `EnergyBonus` of 8 add 8 to its power beside the tag, of a
    // modifier of that bonus (09-zero-hour.md, The Control Rods give power).
    let rods = module(UpgradeEffect::PowerPlant, &["Upgrade_A"]);
    let entry = import.module(sources, plant, &rods, &[]).unwrap();
    assert_eq!(entry.modifier, declared("upgrade_a_power_8"));
    let power = (rules.names.power.clone(), Number::from(8));
    assert_eq!(
        import.effects[&entry.modifier],
        EffectModifier::tagged_adding(&declared("power_plant_upgraded"), BTreeMap::from([power]))
    );
    // An armor's module sets no condition its look tests, nor a radar's, whose modifier gives
    // the radar's tag. A radar conflicts with its player's shortage of power, but one
    // `DisableProof`; one of an object that grants itself its trigger as it is made holds from its
    // spawn, of no trigger (09-zero-hour.md, The radar falls by an upgrade's conflict).
    assert_eq!(upgrade_tag::of(&armor), Ok(None));
    let radar = |disable_proof| module(UpgradeEffect::Radar { disable_proof }, &["Upgrade_A"]);
    assert_eq!(upgrade_tag::of(&radar(false)), Ok(None));
    let short = declared("underpowered");
    for (object, disable_proof, triggers, all, conflicts) in [
        (
            plain,
            false,
            vec![declared("upgrade_a")],
            false,
            vec![declared("upgrade_b"), short.clone()],
        ),
        (
            plain,
            true,
            vec![declared("upgrade_a")],
            false,
            vec![declared("upgrade_b")],
        ),
        (
            center,
            false,
            Vec::new(),
            true,
            vec![declared("upgrade_b"), short],
        ),
        (center, true, Vec::new(), true, vec![declared("upgrade_b")]),
    ] {
        let entry = import
            .module(sources, object, &radar(disable_proof), &[])
            .unwrap();
        assert_eq!(
            (entry.triggers, entry.all, entry.conflicts),
            (triggers, all, conflicts),
            "{} {disable_proof}",
            object.name
        );
        assert_eq!(
            import.effects[&entry.modifier],
            EffectModifier::tagged(&declared("radar"))
        );
    }
    // What converted keeps its modifiers: A's and B's, and the effect's, of the life stat.
    assert_eq!(
        import.upgrades,
        BTreeSet::from([declared("upgrade_a"), declared("upgrade_b")])
    );
    let effect = &import.effects[&declared("upgrade_a_life_50")];
    assert_eq!(
        effect.stats,
        BTreeMap::from([(rules.names.life_stat.clone(), Number::from(50))])
    );
}

#[test]
fn two_upgrades_of_one_modifier_s_name_are_refused() {
    let mut rules = ZeroHourRules::default();
    rules
        .upgrades
        .read(b"Upgrade Upgrade_A\nEnd\nUpgrade UPGRADE_A\nEnd\n")
        .unwrap();
    let production = ProductionImport::default();
    let combat = CombatImport::default();
    let sources = UpgradeSources {
        rules: &rules,
        production: &production,
        combat: &combat,
    };
    let names = ImportNames::default().into_production().into_projectiles();
    let refused = UpgradeImport::of(sources, &names, &mut Stores::default());
    assert!(
        matches!(&refused, Err(ZeroHourError::UpgradeName(name)) if name == "Upgrade_A"),
        "{refused:?}"
    );
}
