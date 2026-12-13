use campfire_codec::Toml;

use super::*;
use crate::zero_hour::error::NameClash;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::modifiers::mode_modifiers::ModifierClash;
use crate::zero_hour::samples::declared;
use crate::zero_hour::types::import_names::ImportNames;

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
    let object = |name: &str| rules.objects.named(name).unwrap();
    let (plain, plant, center) = (object("Plain"), object("Plant"), object("Center"));
    let bonuses = BTreeMap::new();
    let types = ImportNames::default().into_production().into_projectiles();
    let sources = ModuleSources {
        rules: &rules,
        bonuses: &bonuses,
        types: &types,
    };
    let module = |effect, triggers: &[&str]| IniUpgradeModule {
        effect,
        triggers: triggers.iter().map(|&name| name.to_owned()).collect(),
        conflicts: vec!["Upgrade_B".to_owned(), "Upgrade_None".to_owned()],
        all: false,
    };
    let life = |add, change| UpgradeEffect::MaxHealth { add, change };
    let made = |object, module: &IniUpgradeModule, held: &[UpgradeData]| {
        UpgradeImport::module(sources, object, module, held)
    };
    let convert = |module| made(plain, &module, &[]).map(|made| made.entry);
    // 50 more life by A, unless B; a conflict no file defines goes. What converted names its
    // upgrades, A and B, and its effect adds to the life stat.
    let grown = module(life(50.0, HealthChange::AddCurrentToo), &["Upgrade_A"]);
    let declared = declared;
    let ConvertedModule {
        entry,
        effect,
        upgrades,
        start,
    } = made(plain, &grown, &[]).unwrap();
    assert!(start.is_none());
    assert_eq!(
        entry,
        UpgradeData {
            triggers: vec![declared("upgrade_a")],
            all: false,
            sources: NonZeroU32::MIN,
            conflicts: vec![declared("upgrade_b")],
            when: None,
            modifier: declared("upgrade_a_life_50"),
        }
    );
    assert_eq!(upgrades, ["upgrade_a", "upgrade_b"].map(declared));
    let life_stat = rules.names.life_stat.clone();
    assert_eq!(
        effect,
        ImportedModifier::adding([(life_stat, Number::from(50))])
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
            UpgradeEffect::Other("LocomotorSetUpgrade".to_owned()),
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
    let mut held = vec![entry];
    for name in ["upgrade_a_life_50_2", "upgrade_a_life_50_3"] {
        let next = made(plain, &grown, &held).unwrap().entry;
        assert_eq!(next.modifier, declared(name));
        held.push(next);
    }
    // An armor of A's twice is one flag, of one modifier.
    let armor = module(UpgradeEffect::Armor, &["Upgrade_A"]);
    let held = [made(plain, &armor, &[]).unwrap().entry];
    let twice = made(plain, &armor, &held).unwrap().entry;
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
        let looked = made(plain, &looked, &[]).unwrap();
        assert_eq!(looked.entry.modifier, declared(modifier));
        assert_eq!(looked.effect, ImportedModifier::tagged(&declared(tag)));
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
    let bunker = made(plain, &bunker, &[]).unwrap();
    let created = declared("upgrade_a_created");
    assert_eq!(bunker.effect, ImportedModifier::tagged(&created));
    assert_eq!(bunker.entry.modifier, created);
    // Passengers that fire by an upgrade fire while their container holds the first trigger's
    // tag suffixed `fire` (04-capabilities/interaction.md, A rider's fire follows its container's
    // tags).
    let fire = module(UpgradeEffect::PassengersFire, &["Upgrade_A"]);
    let fire = made(plain, &fire, &[]).unwrap();
    let fires = declared("upgrade_a_fire");
    assert_eq!(fire.effect, ImportedModifier::tagged(&fires));
    assert_eq!(fire.entry.modifier, fires);
    // A camouflage gives the tag a stealth that is not innate requires (09-zero-hour.md, Camouflage
    // is a tag).
    let camouflage = module(UpgradeEffect::Stealth, &["Upgrade_A"]);
    let camouflage = made(plain, &camouflage, &[]).unwrap();
    assert_eq!(
        camouflage.effect,
        ImportedModifier::tagged(&declared("can_stealth"))
    );
    assert_eq!(camouflage.entry.modifier, declared("upgrade_a_stealth"));
    // The rods of an object of an `EnergyBonus` of 8 add 8 to its power beside the tag, of a
    // modifier of that bonus (09-zero-hour.md, The Control Rods give power).
    let rods = module(UpgradeEffect::PowerPlant, &["Upgrade_A"]);
    let rods = made(plant, &rods, &[]).unwrap();
    assert_eq!(rods.entry.modifier, declared("upgrade_a_power_8"));
    let power = (rules.names.power.clone(), Number::from(8));
    assert_eq!(
        rods.effect,
        ImportedModifier {
            tags: vec![declared("power_plant_upgraded")],
            ..ImportedModifier::adding([power])
        }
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
            false,
            vec![declared("upgrade_b"), short],
        ),
        (center, true, Vec::new(), false, vec![declared("upgrade_b")]),
    ] {
        let ConvertedModule {
            entry,
            effect,
            upgrades,
            start: _,
        } = made(object, &radar(disable_proof), &[]).unwrap();
        assert_eq!(
            (entry.triggers, entry.all, entry.conflicts),
            (triggers, all, conflicts),
            "{} {disable_proof}",
            object.name
        );
        assert_eq!(effect, ImportedModifier::tagged(&declared("radar")));
        // Its module's trigger and conflict stay upgrades of the mode, whatever its entry holds.
        assert_eq!(upgrades, ["upgrade_a", "upgrade_b"].map(declared));
    }
}

/// A tank of two modules of one trigger and effect, of an unconverted set, and of an effect the
/// import does not convert; a research of another upgrade.
#[test]
fn the_upgrades_give_the_mode_each_modifier_once_and_refuse_a_name_taken() {
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&["Object Tank
 Behavior = ArmorUpgrade M1
  TriggeredBy = Upgrade_A
 End
          Behavior = ArmorUpgrade M2
  TriggeredBy = Upgrade_A
  ConflictsWith = Upgrade_B
 End
          Behavior = LocomotorSetUpgrade M3
  TriggeredBy = Upgrade_A
 End
End
"]));
    rules
        .upgrades
        .read(
            b"Upgrade Upgrade_A
End
Upgrade Upgrade_B
End
",
        )
        .unwrap();
    let mut names = ImportNames::default();
    let tank = rules.objects.named("Tank").unwrap();
    names.unit_type(tank, &rules).unwrap();
    let names = names.into_production().into_projectiles();
    let (production, combat) = (ProductionImport::default(), CombatImport::default());
    let sources = UpgradeSources {
        rules: &rules,
        production: &production,
        combat: &combat,
    };
    let mut stores = Stores::default();
    UpgradeImport::convert(sources, &names, &mut stores).unwrap();
    // The two armors share one effect's modifier, and A and B are each one upgrade of nothing.
    let given: Vec<_> = stores.modifiers.iter().collect();
    let declared = declared;
    let nothing = ImportedModifier::default();
    let armor = ImportedModifier::tagged(&rules.names.armor_upgrade);
    assert_eq!(
        given,
        [
            (&declared("upgrade_a"), &nothing),
            (&declared("upgrade_a_armor"), &armor),
            (&declared("upgrade_b"), &nothing),
        ]
    );
    let entries = &stores.additions.get(&TypeName::named("tank")).unwrap();
    assert_eq!(entries.upgrades.as_ref().unwrap().0.len(), 2);
    // The module dropped is a loss of its object, its class and its cause.
    assert_eq!(
        stores.losses.finish(),
        [ImportLoss::UpgradeModule {
            object: "Tank".to_owned(),
            class: "LocomotorSetUpgrade".to_owned(),
            cause: UpgradeDropCause::Effect,
        }]
    );
    // An effect's modifier of a name a weapon's stage took is refused, with both sources.
    let mut taken = Stores::default();
    let stage = ModifierSource::WeaponStage;
    (taken.modifiers)
        .insert(stage, declared("upgrade_a_armor"), nothing)
        .unwrap();
    let refused = UpgradeImport::convert(sources, &names, &mut taken);
    assert!(
        matches!(
            &refused,
            Err(ZeroHourError::Modifier(clash)) if *clash == ModifierClash {
                name: declared("upgrade_a_armor"),
                first: stage,
                second: ModifierSource::UpgradeEffect,
            }
        ),
        "{refused:?}"
    );
}

/// A bunker of a minefield of its upgrade, a second of its trigger and mine that reaches further,
/// one at its death, one of no circles, and one of a mine no file defines; a wall of a field of
/// its own upgrade that reaches 80 and clears half a mine's radius; their mine, of a radius of
/// 30.
#[test]
fn a_minefield_lays_its_planned_mine_in_rings_about_its_built_unit_as_its_modifier_starts() {
    let field = |lines: &str| {
        format!(
            " Behavior = GenerateMinefieldBehavior M\n  MineName = Mine\n  SmartBorder = Yes\n  \
             AlwaysCircular = Yes\n  TriggeredBy = Upgrade_Mines\n{lines} End\n"
        )
    };
    let bunker = [
        field(""),
        field("  DistanceAroundObject = 80\n"),
        field("  GenerateOnlyOnDeath = Yes\n"),
        field("  AlwaysCircular = No\n"),
        field("  MineName = Nothing\n"),
    ]
    .concat();
    let bunker = format!("Object Bunker\n KindOf = STRUCTURE\n{bunker}End\n");
    let wall = field("  DistanceAroundObject = 80\n  SkipIfThisMuchUnderStructure = 50%\n")
        .replace("Upgrade_Mines", "Upgrade_Wall");
    let wall = format!("Object Wall\n KindOf = STRUCTURE\n{wall}End\n");
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[
        &bunker,
        &wall,
        "Object Mine\n Geometry = CYLINDER\n GeometryMajorRadius = 30.0\nEnd\n",
    ]));
    (rules
        .upgrades
        .read(b"Upgrade Upgrade_Mines\nEnd\nUpgrade Upgrade_Wall\nEnd\n"))
    .unwrap();
    let mut names = ImportNames::default();
    for object in ["Bunker", "Wall"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    // Production plans the mine, which no command set makes.
    let mut names = names.into_production();
    UpgradeImport::plan(&rules, &mut names).unwrap();
    let names = names.into_projectiles();
    assert!(names.has(&TypeName::named("mine")));
    let (production, combat) = (ProductionImport::default(), CombatImport::default());
    let sources = UpgradeSources {
        rules: &rules,
        production: &production,
        combat: &combat,
    };
    let mut stores = Stores::default();
    let upgrades = UpgradeImport::convert(sources, &names, &mut stores).unwrap();
    // The bunker's entry gives the minefield's modifier once it is built, whose start casts the
    // action of its name.
    let id = declared("upgrade_mines_minefield");
    let entries = stores.additions.get(&TypeName::named("bunker")).unwrap();
    let entries = &entries.upgrades.as_ref().unwrap().0;
    assert_eq!(
        entries[..],
        [UpgradeData {
            triggers: vec![declared("upgrade_mines")],
            all: false,
            sources: NonZeroU32::MIN,
            conflicts: Vec::new(),
            when: Some(rules.names.built.clone()),
            modifier: id.clone(),
        }]
    );
    let given: Vec<_> = stores.modifiers.iter().collect();
    let laying = |id: &DeclaredName| ImportedModifier {
        start_action: Some(id.clone()),
        ..ImportedModifier::default()
    };
    let nothing = ImportedModifier::default();
    let wall_id = declared("upgrade_wall_minefield");
    assert_eq!(
        given,
        [
            (&declared("upgrade_mines"), &nothing),
            (&id, &laying(&id)),
            (&declared("upgrade_wall"), &nothing),
            (&wall_id, &laying(&wall_id)),
        ]
    );
    // Its action spawns the mine at the bunker in rings 2 · 30 = 60 apart out to the shipped 40,
    // and none within 30 · 0.33 of a structure, each the game's `f32`.
    // The wall's reaches 80 and clears 30 · 0.5 = 15.
    let start = |id, reach, clear| {
        assert_eq!(
            Toml::write(&upgrades.starts[id]),
            format!(
                "kind = \"start\"\ntargeting = \"all\"\n\n[[on_resolve]]\n\n\
                 [on_resolve.spawn]\nunit_type = \"mine\"\n\n[on_resolve.spawn.border]\n\
                 reach = \"{reach}\"\nspacing = \"60\"\n\n[on_resolve.spawn.clear]\n\
                 of = \"all:structure\"\nradius = \"{clear}\"\n"
            )
        );
    };
    assert_eq!(upgrades.starts.keys().collect::<Vec<_>>(), [&id, &wall_id]);
    start(&id, 40, game_float::to_num(30.0 * 0.33).unwrap());
    start(&wall_id, 80, Num::int(15));
    // The field that reaches further, at its death, of no circles, and of no mine each drop by
    // their causes.
    let dropped = |cause| ImportLoss::UpgradeModule {
        object: "Bunker".to_owned(),
        class: "GenerateMinefieldBehavior".to_owned(),
        cause,
    };
    assert_eq!(
        stores.losses.finish(),
        [
            UpgradeDropCause::FieldClash,
            UpgradeDropCause::FieldAtDeath,
            UpgradeDropCause::FieldShape,
            UpgradeDropCause::NoMine,
        ]
        .map(dropped)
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
    let refused = UpgradeImport::convert(sources, &names, &mut Stores::default());
    let clash = NameClash {
        space: NameSpace::Upgrade,
        first: "UPGRADE_A".to_owned(),
        second: "Upgrade_A".to_owned(),
    };
    assert!(
        matches!(&refused, Err(ZeroHourError::Name(NameError::Clash(held))) if *held == clash),
        "{refused:?}"
    );
}
