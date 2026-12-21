use std::num::NonZeroU16;

use campfire_codec::Toml;
use campfire_combat::MineData;
use campfire_math::Num;
use campfire_progression::{Thresholds, TrackData};
use campfire_projectiles::{FreeFallData, ProjectileData, ProjectileFlightData, ProjectileHits};
use campfire_values::{EngineStat, FilterTag, Share, TagFilterData};

use super::*;
use crate::zero_hour::error::NameClash;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::format::ini::object_ini::ini_spy_vision::IniSpyVision;
use crate::zero_hour::format::ini::object_ini::object_kinds::{ObjectKind, ObjectKinds};
use crate::zero_hour::samples::declared;
use crate::zero_hour::stages::supply_import::ImportedGather;
use crate::zero_hour::types::import_names::ImportNames;
use crate::zero_hour::types::imported_type::ImportedType;

#[test]
fn a_module_converts_by_its_triggers_effect_and_life_change_or_drops_by_the_first_it_fails() {
    // A list that makes a bunker of a transport inside its object, and one that makes it beside.
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[
            "Object Bunker\n KindOf = PORTABLE_STRUCTURE\n Behavior = TransportContain M\n  Slots = 5\n End\nEnd\n",
            "Object Plain\nEnd\nObject Plant\n EnergyBonus = 8\n Behavior = PowerPlantUpdate M\n  \
             RodsExtendTime = 600\n End\nEnd\nObject Dim\n EnergyBonus = 8\nEnd\n\
             Object Bare\n Behavior = PowerPlantUpdate M\n End\nEnd\n\
             Object Seer\n VisionRange = 100\nEnd\n",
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
    // A plant's rods take its `RodsExtendTime`, 0 when its update gives none, and a plant of no
    // update has none.
    let rods_ms = ["Plant", "Bare", "Dim"].map(|name| object(name).rods_ms());
    assert_eq!(rods_ms, [Some(600), Some(0), None]);
    let bonuses = BTreeMap::new();
    let types = ImportNames::default().into_production().into_projectiles();
    let mines = BTreeSet::new();
    let veterancy = VeterancyImport::default();
    let production = ProductionImport::default();
    let sources = ModuleSources {
        rules: &rules,
        production: &production,
        bonuses: &bonuses,
        types: &types,
        mines: &mines,
        veterancy: &veterancy,
    };
    let module = |effect, triggers: &[&str]| IniUpgradeModule {
        effect,
        triggers: triggers.iter().map(|&name| name.to_owned()).collect(),
        conflicts: vec!["Upgrade_B".to_owned(), "Upgrade_None".to_owned()],
        removes: Vec::new(),
        all: false,
    };
    let life = |add, change| UpgradeEffect::MaxHealth { add, change };
    let made = |object, module: &IniUpgradeModule, held: &[UpgradeData]| {
        let holder = ModuleHolder {
            name: &TypeName::named("plain"),
            object,
            mover: None,
            held,
        };
        let made = UpgradeImport::module(sources, holder, module)?;
        assert_eq!(made.upgrade_dropped, None);
        let [made] = <[_; 1]>::try_from(made.converted).expect("one entry of no upgraded field");
        Ok(made)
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
        starts,
        modifiers,
        spies,
    } = made(plain, &grown, &[]).unwrap();
    assert!(starts.is_empty());
    assert!(modifiers.is_empty());
    assert!(spies.is_empty());
    assert_eq!(
        entry,
        UpgradeData {
            triggers: vec![declared("upgrade_a")],
            all: false,
            sources: NonZeroU32::MIN,
            conflicts: vec![declared("upgrade_b")],
            when: None,
            below: None,
            stays: true,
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
    // A model condition and sub-objects each give the tag its look tests: the condition's, or for
    // sub-objects, which set none, one of the first trigger's; a radar gives the tag the minimap
    // shows by.
    let sub_objects = UpgradeEffect::SubObjects {
        show: vec!["Rods".to_owned()],
        hide: Vec::new(),
    };
    for (effect, modifier, tag) in [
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
    // The rods of an object of an `EnergyBonus` of 8 add 8 to its power, of a modifier of that
    // bonus, once it is built (09-zero-hour.md, The Control Rods give power); its start gives the
    // extending tag for its `RodsExtendTime`, 600 ms, whose expiry gives the extended tag for good
    // (09-zero-hour.md, The rods extend for a time). A plant of no `PowerPlantUpdate` extends
    // none, so its modifier starts nothing.
    let rods = module(UpgradeEffect::PowerPlant, &["Upgrade_A"]);
    let power = (rules.names.power.clone(), Number::from(8));
    let powered = declared("upgrade_a_power_8");
    let [extending, extended] = ["power_plant_upgrading", "power_plant_upgraded"].map(declared);
    let ConvertedModule {
        entry,
        effect,
        upgrades: _,
        starts,
        modifiers,
        spies: _,
    } = made(plant, &rods, &[]).unwrap();
    assert_eq!(
        (&entry.modifier, &entry.when),
        (&powered, &Some(rules.names.built.clone()))
    );
    assert_eq!(
        effect,
        ImportedModifier {
            start_action: Some(powered.clone()),
            ..ImportedModifier::adding([power.clone()])
        }
    );
    let head = "kind = \"start\"\ntargeting = \"all\"\n\n[[on_resolve]]\n\n[on_resolve.modifier]\n";
    let starts: Vec<_> = (starts.iter())
        .map(|start| (start.id.clone(), Toml::write(&start.start.table())))
        .collect();
    assert_eq!(
        starts,
        [
            (
                powered,
                format!("{head}duration_ms = 600\nid = \"power_plant_upgrading\"\n")
            ),
            (
                extended.clone(),
                format!("{head}id = \"power_plant_upgraded\"\n")
            ),
        ]
    );
    let modifiers: Vec<_> = (modifiers.into_iter())
        .map(|modifier| (modifier.name, modifier.effect))
        .collect();
    assert_eq!(
        modifiers,
        [
            (
                extending.clone(),
                ImportedModifier {
                    expire_action: Some(extended.clone()),
                    ..ImportedModifier::tagged(&extending)
                }
            ),
            (extended.clone(), ImportedModifier::tagged(&extended)),
        ]
    );
    let dim = made(object("Dim"), &rods, &[]).unwrap();
    assert_eq!(dim.effect, ImportedModifier::adding([power]));
    assert!(dim.starts.is_empty());
    assert!(dim.modifiers.is_empty());
    assert_eq!(upgrade_tag::of(&rods), Ok(Some(extended)));
    // A satellite hack's spy holds while its object holds the first trigger's tag suffixed `spy`
    // and is not disabled: for good of the first hack, on command centers alone; for 20 s of each
    // 260 s of the second, on every unit, its start giving the modifier on, whose end gives the
    // modifier off for 240 s, whose end gives it on again (09-zero-hour.md, A satellite hack is its
    // upgrade's spy).
    let spy = |kinds, self_powered, duration_ms, interval_ms| IniSpyVision {
        needs_upgrade: true,
        self_powered,
        duration_ms,
        interval_ms,
        kinds,
    };
    let every = KindMask::of(ObjectKinds::EVERY);
    let centers = KindMask::of(ObjectKinds::of(&[ObjectKind::CommandCenter]));
    let spying = |spy| module(UpgradeEffect::SpyVision(spy), &["Upgrade_A"]);
    let spied = declared("upgrade_a_spy");
    let spy_on = |tags: Vec<FilterTag>| SpyData {
        on: FilterData {
            relations: RelationSet::Hostiles,
            tags,
        },
        requires: TagFilterData::new([
            FilterTag {
                name: spied.clone(),
                negated: false,
            },
            FilterTag {
                name: rules.names.disabled.clone(),
                negated: true,
            },
        ]),
    };
    let seer = object("Seer");
    let first = made(seer, &spying(spy(centers, true, 0.0, 0.0)), &[]).unwrap();
    assert_eq!(first.entry.modifier, spied);
    assert_eq!(first.effect, ImportedModifier::tagged(&spied));
    assert!(first.starts.is_empty());
    assert!(first.modifiers.is_empty());
    let command_center = FilterTag {
        name: rules.names.command_center.clone(),
        negated: false,
    };
    assert_eq!(first.spies, [spy_on(vec![command_center])]);
    // A spy that turns itself on again the frame it turns off is on for good, as is one of no
    // time on.
    for forever in [
        spy(every, true, 20000.0, 0.0),
        spy(every, false, 0.0, 240000.0),
    ] {
        let forever = made(seer, &spying(forever), &[]).unwrap();
        assert_eq!(forever.effect, ImportedModifier::tagged(&spied));
        assert_eq!(forever.spies, [spy_on(Vec::new())]);
    }
    let second = made(seer, &spying(spy(every, true, 20000.0, 240000.0)), &[]).unwrap();
    let [on, off] = ["upgrade_a_spy_on", "upgrade_a_spy_off"].map(declared);
    assert_eq!(
        second.effect,
        ImportedModifier {
            start_action: Some(spied.clone()),
            ..ImportedModifier::default()
        }
    );
    let starts: Vec<_> = (second.starts.iter())
        .map(|start| (start.id.clone(), Toml::write(&start.start.table())))
        .collect();
    assert_eq!(
        starts,
        [
            (
                spied.clone(),
                format!("{head}duration_ms = 20000\nid = \"upgrade_a_spy_on\"\n")
            ),
            (
                off.clone(),
                format!("{head}duration_ms = 240000\nid = \"upgrade_a_spy_off\"\n")
            ),
            (
                on.clone(),
                format!("{head}duration_ms = 20000\nid = \"upgrade_a_spy_on\"\n")
            ),
        ]
    );
    let modifiers: Vec<_> = (second.modifiers.into_iter())
        .map(|modifier| (modifier.name, modifier.effect))
        .collect();
    assert_eq!(
        modifiers,
        [
            (
                on.clone(),
                ImportedModifier {
                    expire_action: Some(off.clone()),
                    ..ImportedModifier::tagged(&spied)
                }
            ),
            (
                off,
                ImportedModifier {
                    expire_action: Some(on),
                    ..ImportedModifier::default()
                }
            ),
        ]
    );
    assert_eq!(second.spies, [spy_on(Vec::new())]);
    // A spy of an object of no sight, or of a kind the import does not read, drops.
    let blind = made(plain, &spying(spy(every, true, 0.0, 0.0)), &[]);
    assert_eq!(blind.err(), Some(UpgradeDropCause::NoSight));
    let unread = KindMask {
        unread: true,
        ..centers
    };
    let unread = made(seer, &spying(spy(unread, true, 0.0, 0.0)), &[]);
    assert_eq!(unread.err(), Some(UpgradeDropCause::Kinds));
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
            starts: _,
            modifiers: _,
            spies: _,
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
          Behavior = StatusBitsUpgrade M3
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
    let veterancy = VeterancyImport::default();
    let sources = UpgradeSources {
        rules: &rules,
        production: &production,
        combat: &combat,
        veterancy: &veterancy,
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
            class: "StatusBitsUpgrade".to_owned(),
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
/// its own upgrade that reaches 80 and clears half a mine's radius; a fired cluster of a field at
/// its death and one of its upgrade; their mine, of a radius of 30.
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
    let upgradable = "  Upgradable = Yes\n  UpgradedMineName = Emp\n";
    let wall = field(&format!(
        "  DistanceAroundObject = 80\n  SkipIfThisMuchUnderStructure = 50%\n{upgradable}  \
         UpgradedTriggeredBy = Upgrade_Emp\n"
    ))
    .replace("Upgrade_Mines", "Upgrade_Wall");
    let wall = format!("Object Wall\n KindOf = STRUCTURE\n{wall}End\n");
    let tower = field(upgradable).replace("Upgrade_Mines", "Upgrade_Tower");
    let tower = format!("Object Tower\n KindOf = STRUCTURE\n{tower}End\n");
    let gate = field(
        "  Upgradable = Yes\n  UpgradedMineName = Dud\n  UpgradedTriggeredBy = Upgrade_Emp\n",
    )
    .replace("Upgrade_Mines", "Upgrade_Gate");
    let gate = format!("Object Gate\n KindOf = STRUCTURE\n{gate}End\n");
    let cluster = [field("  GenerateOnlyOnDeath = Yes\n"), field("")].concat();
    let cluster = format!("Object Cluster\n KindOf = PROJECTILE\n{cluster}End\n");
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[
        &bunker,
        &wall,
        &tower,
        &gate,
        &cluster,
        "Object Mine\n Geometry = CYLINDER\n GeometryMajorRadius = 30.0\nEnd\n",
        "Object Emp\n Geometry = CYLINDER\n GeometryMajorRadius = 20.0\nEnd\n",
        "Object Dud\n Geometry = CYLINDER\n GeometryMajorRadius = 20.0\nEnd\n",
    ]));
    (rules.upgrades.read(
        b"Upgrade Upgrade_Mines\nEnd\nUpgrade Upgrade_Wall\nEnd\nUpgrade Upgrade_Emp\nEnd\n\
          Upgrade Upgrade_Tower\nEnd\nUpgrade Upgrade_Gate\nEnd\n",
    ))
    .unwrap();
    let mut names = ImportNames::default();
    for object in ["Bunker", "Wall", "Tower", "Gate"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    // Production plans the mine and the mine laid in its place, which no command set makes.
    let mut names = names.into_production();
    UpgradeImport::plan(&rules, &mut names).unwrap();
    let mut names = names.into_projectiles();
    let cluster = rules.objects.named("Cluster").unwrap();
    let fall = FreeFallData::new(Num::int(64), Num::ONE).unwrap();
    let flight = ProjectileData::new(
        Num::int(64),
        Num::ZERO,
        ProjectileHits::Nothing,
        ProjectileFlightData::Fall(fall),
    )
    .unwrap();
    let fired = ImportedType::projectile(flight, cluster, &rules).unwrap();
    (names.projectile(TypeName::named("cluster"), cluster, fired)).unwrap();
    assert!(names.has(&TypeName::named("mine")));
    assert!(names.has(&TypeName::named("emp")));
    assert!(names.has(&TypeName::named("dud")));
    let (production, combat) = (ProductionImport::default(), CombatImport::default());
    let veterancy = VeterancyImport::default();
    let sources = UpgradeSources {
        rules: &rules,
        production: &production,
        combat: &combat,
        veterancy: &veterancy,
    };
    // Combat made the mine and the EMP mine mines, and not the dud, whose weapon it dropped.
    let mut stores = Stores::default();
    for mine in ["mine", "emp"] {
        stores.additions.type_mut(&TypeName::named(mine)).mine = Some(MineData {
            weapon: declared("blast"),
            touchers: vec![FilterData::parse("enemies").unwrap()],
            count: NonZeroU16::MIN,
            moved: Num::ZERO,
            spend: declared("unresistable"),
            least: None,
            drain: None,
        });
    }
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
            below: None,
            stays: true,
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
    let emp_id = declared("upgrade_emp_minefield");
    let gate_id = declared("upgrade_gate_minefield");
    let tower_id = declared("upgrade_tower_minefield");
    assert_eq!(
        given,
        [
            (&declared("upgrade_emp"), &nothing),
            (&emp_id, &laying(&emp_id)),
            (&declared("upgrade_gate"), &nothing),
            (&gate_id, &laying(&gate_id)),
            (&declared("upgrade_mines"), &nothing),
            (&id, &laying(&id)),
            (&declared("upgrade_tower"), &nothing),
            (&tower_id, &laying(&tower_id)),
            (&declared("upgrade_wall"), &nothing),
            (&wall_id, &laying(&wall_id)),
        ]
    );
    // The gate's and the tower's fields, whose upgraded fields drop, keep their mines past any
    // upgrade.
    for (object, trigger, id) in [
        ("gate", "upgrade_gate", &gate_id),
        ("tower", "upgrade_tower", &tower_id),
    ] {
        let entries = stores.additions.get(&TypeName::named(object)).unwrap();
        assert_eq!(
            entries.upgrades.as_ref().unwrap().0[..],
            [UpgradeData {
                triggers: vec![declared(trigger)],
                all: false,
                sources: NonZeroU32::MIN,
                conflicts: Vec::new(),
                when: Some(rules.names.built.clone()),
                below: None,
                stays: true,
                modifier: id.clone(),
            }],
            "{object}"
        );
    }
    // The wall's field holds while its upgraded trigger does not; the upgraded field, of both.
    let entries = stores.additions.get(&TypeName::named("wall")).unwrap();
    let entries = &entries.upgrades.as_ref().unwrap().0;
    assert_eq!(
        entries[..],
        [
            UpgradeData {
                triggers: vec![declared("upgrade_wall")],
                all: false,
                sources: NonZeroU32::MIN,
                conflicts: vec![declared("upgrade_emp")],
                when: Some(rules.names.built.clone()),
                below: None,
                stays: true,
                modifier: wall_id.clone(),
            },
            UpgradeData {
                triggers: vec![declared("upgrade_wall"), declared("upgrade_emp")],
                all: true,
                sources: NonZeroU32::MIN,
                conflicts: Vec::new(),
                when: Some(rules.names.built.clone()),
                below: None,
                stays: true,
                modifier: emp_id.clone(),
            }
        ]
    );
    // Its action spawns the mine at the bunker, each an orphan of the bunker as it goes, in rings
    // 2 · 30 = 60 apart out to the shipped 40, and none within 30 · 0.33 of a structure, each the
    // game's `f32`. The wall's reaches 80 and clears 30 · 0.5 = 15; its upgraded field's ends the
    // wall's mines with no death, and lays its own 2 · 20 = 40 apart, clear by 20 · 0.5 = 10.
    let spawn = |mine: &str, spacing, reach, clear| {
        format!(
            "[[on_resolve]]\n\n[on_resolve.spawn]\ntethered = \"orphans\"\nunit_type = \"{mine}\"\n\n\
             [on_resolve.spawn.border]\nreach = \"{reach}\"\nspacing = \"{spacing}\"\n\n\
             [on_resolve.spawn.clear]\nof = \"all:structure\"\nradius = \"{clear}\"\n"
        )
    };
    let head = "kind = \"start\"\ntargeting = \"all\"\n\n";
    let start = |id, effects: String| {
        assert_eq!(
            Toml::write(&upgrades.starts[id].table()),
            format!("{head}{effects}")
        );
    };
    assert_eq!(
        upgrades.starts.keys().collect::<Vec<_>>(),
        [&emp_id, &gate_id, &id, &tower_id, &wall_id]
    );
    let standard = || spawn("mine", 60, 40, game_float::to_num(30.0 * 0.33).unwrap());
    for id in [&id, &gate_id, &tower_id] {
        start(id, standard());
    }
    start(&wall_id, spawn("mine", 60, 80, Num::int(15)));
    let ended =
        "[[on_resolve]]\n\n[on_resolve.end_tethered]\nend = \"leaves\"\nunit_type = \"mine\"\n\n";
    start(
        &emp_id,
        format!("{ended}{}", spawn("emp", 40, 80, Num::int(10))),
    );
    // The field that reaches further, at its death, of no circles, and of no mine each drop by
    // their causes, the upgraded fields of the gate's dud, which is no mine, and of the tower's
    // field of no upgraded trigger, and the cluster's field of its upgrade, as it is fired; its
    // field at its death is its strike's.
    let dropped = |object: &str, cause| ImportLoss::UpgradeModule {
        object: object.to_owned(),
        class: "GenerateMinefieldBehavior".to_owned(),
        cause,
    };
    assert_eq!(
        stores.losses.finish(),
        [
            dropped("Bunker", UpgradeDropCause::FieldClash),
            dropped("Bunker", UpgradeDropCause::FieldAtDeath),
            dropped("Bunker", UpgradeDropCause::FieldShape),
            dropped("Bunker", UpgradeDropCause::NoMine),
            dropped("Cluster", UpgradeDropCause::Projectile),
            dropped("Gate", UpgradeDropCause::NoMine),
            dropped("Tower", UpgradeDropCause::FieldUpgrade),
        ]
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
    let veterancy = VeterancyImport::default();
    let sources = UpgradeSources {
        rules: &rules,
        production: &production,
        combat: &combat,
        veterancy: &veterancy,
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

/// The release game's locomotors of a GLA worker and a Battlemaster, each with its upgraded one,
/// and a pilot's, whose upgraded one is 5 faster.
const LOCOMOTORS: &str = "Locomotor FastHumanLocomotor
  Surfaces = GROUND RUBBLE
  Speed = 25
  SpeedDamaged = 15
  TurnRate = 500
  Acceleration = 100
  AccelerationDamaged = 50
  Braking = 100
  Appearance = TWO_LEGS
End
Locomotor WorkerShoesLocomotor
  Surfaces = GROUND RUBBLE
  Speed = 30
  SpeedDamaged = 20
  TurnRate = 500
  Acceleration = 150
  AccelerationDamaged = 75
  Braking = 150
  Appearance = TWO_LEGS
End
Locomotor BattleMasterLocomotor
  Surfaces = GROUND RUBBLE
  Speed = 25
  SpeedDamaged = 25
  TurnRate = 180
  Acceleration = 1000
  Braking = 1000
  Appearance = TREADS
End
Locomotor NuclearBattleMasterLocomotor
  Surfaces = GROUND RUBBLE
  Speed = 35
  SpeedDamaged = 32
  TurnRate = 180
  Acceleration = 1000
  Braking = 1000
  Appearance = TREADS
End
Locomotor BasicHumanLocomotor
  Surfaces = GROUND RUBBLE
  Speed = 20
  SpeedDamaged = 10
  TurnRate = 500
  Acceleration = 100
  Appearance = TWO_LEGS
End
Locomotor BasicHumanLocomotorPlus25
  Surfaces = GROUND RUBBLE
  Speed = 25
  SpeedDamaged = 15
  TurnRate = 500
  Acceleration = 100
  Appearance = TWO_LEGS
End
";

/// A worker whose shoes upgrade its locomotor and its armor, the armor withheld at elite; two
/// Battlemasters whose nuclear tanks upgrade theirs; a pilot whose heroic level upgrades its
/// locomotor and whose regular one its armor; and a walker of no upgraded set.
#[test]
fn a_locomotor_set_upgrade_adds_its_sets_change_and_its_hurts_and_a_level_upgrade_is_its_modifier()
{
    let set = |normal: &str, upgraded: &str, trigger: &str, more: &str| {
        format!(
            "  Locomotor = SET_NORMAL {normal}\n  Locomotor = SET_NORMAL_UPGRADED {upgraded}\n  \
             Geometry = CYLINDER\n  GeometryMajorRadius = 10.0\n  \
             Behavior = LocomotorSetUpgrade M1\n    TriggeredBy = {trigger}\n  End\n{more}"
        )
    };
    let armor = |trigger: &str, conflict: &str| {
        format!(
            "  Behavior = ArmorUpgrade M2\n    TriggeredBy = {trigger}\n    \
             ConflictsWith = {conflict}\n  End\n"
        )
    };
    let worker = set(
        "FastHumanLocomotor",
        "WorkerShoesLocomotor",
        "Upgrade_Shoes",
        &armor("Upgrade_Shoes", "Upgrade_Veterancy_ELITE"),
    );
    let tank = set(
        "BattleMasterLocomotor",
        "NuclearBattleMasterLocomotor",
        "Upgrade_Nuclear",
        "",
    );
    let pilot = set(
        "BasicHumanLocomotor",
        "BasicHumanLocomotorPlus25",
        "Upgrade_Veterancy_HEROIC",
        &armor("Upgrade_Veterancy_REGULAR", "Upgrade_Shoes"),
    );
    let walker = "  Locomotor = SET_NORMAL BasicHumanLocomotor\n  Geometry = CYLINDER\n  \
                  GeometryMajorRadius = 10.0\n  Behavior = LocomotorSetUpgrade M1\n    \
                  TriggeredBy = Upgrade_Shoes\n  End\n";
    let objects = [
        ("Worker", worker.as_str()),
        ("Tank", tank.as_str()),
        ("Twin", tank.as_str()),
        ("Pilot", pilot.as_str()),
        ("Walker", walker),
    ]
    .map(|(name, body)| format!("Object {name}\n{body}End\n"));
    let mut rules =
        ZeroHourRules::of_objects(ObjectIni::of(&objects.each_ref().map(String::as_str)));
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    rules.game_data.really_damaged_threshold = 0.5;
    rules
        .upgrades
        .read(b"Upgrade Upgrade_Shoes\nEnd\nUpgrade Upgrade_Nuclear\nEnd\n")
        .unwrap();
    let mut names = ImportNames::default();
    for object in ["Worker", "Tank", "Twin", "Pilot", "Walker"] {
        names
            .unit_type(rules.objects.named(object).unwrap(), &rules)
            .unwrap();
    }
    let names = names.into_production().into_projectiles();
    let (production, combat) = (ProductionImport::default(), CombatImport::default());
    let levels = ["veteran", "elite", "heroic"].map(declared);
    let thresholds = Thresholds::new([10, 20, 30].map(Num::int)).unwrap();
    let veterancy = VeterancyImport {
        track: Some((
            declared("veterancy"),
            TrackData {
                modifiers: levels.to_vec(),
                ..TrackData::new(thresholds, true)
            },
        )),
        ..VeterancyImport::default()
    };
    let sources = UpgradeSources {
        rules: &rules,
        production: &production,
        combat: &combat,
        veterancy: &veterancy,
    };
    let mut stores = Stores::default();
    UpgradeImport::convert(sources, &names, &mut stores).unwrap();
    let entries = |object: &str| {
        let added = stores.additions.get(&TypeName::named(object)).unwrap();
        added.upgrades.as_ref().unwrap().0.clone()
    };
    let half = Share::billionths(500_000_000).unwrap();
    let entry = |trigger: &str, conflicts: &[&str], below, modifier: &str| UpgradeData {
        triggers: vec![declared(trigger)],
        all: false,
        sources: NonZeroU32::MIN,
        conflicts: conflicts.iter().map(|&name| declared(name)).collect(),
        when: None,
        below,
        stays: below.is_none(),
        modifier: declared(modifier),
    };
    // The worker's shoes: 30 − 25 = 5 faster and 150 − 100 = 50 quicker, for good; hurt, its
    // shoes' −10 and −75 less its own's −10 and −50, so 25 slower to quicken while hurt, its
    // speed the shoes' 20 exactly: 25 + 5 − 10. Its armor's conflict at elite is the elite's
    // modifier, which is no upgrade of the mode.
    let shoes = "workershoeslocomotor_fasthumanlocomotor";
    let shoes_hurt = "workershoeslocomotor_fasthumanlocomotor_hurt";
    assert_eq!(
        entries("worker"),
        [
            entry("upgrade_shoes", &[], None, shoes),
            entry("upgrade_shoes", &[], Some(half), shoes_hurt),
            entry("upgrade_shoes", &["elite"], None, "upgrade_shoes_armor"),
        ]
    );
    // The Battlemasters', of no hurt of their own: 10 faster, and hurt 3 slower, one pair's
    // modifiers shared by both.
    let nuclear = "nuclearbattlemasterlocomotor_battlemasterlocomotor";
    let nuclear_hurt = "nuclearbattlemasterlocomotor_battlemasterlocomotor_hurt";
    let tank = [
        entry("upgrade_nuclear", &[], None, nuclear),
        entry("upgrade_nuclear", &[], Some(half), nuclear_hurt),
    ];
    assert_eq!(entries("tank"), tank);
    assert_eq!(entries("twin"), tank);
    // The pilot's, by its heroic level's modifier: 5 faster, its hurt alike, so no hurt entry;
    // its armor by a regular level, which gives no upgrade, drops.
    assert_eq!(
        entries("pilot"),
        [entry(
            "heroic",
            &[],
            None,
            "basichumanlocomotorplus25_basichumanlocomotor"
        )]
    );
    let adds = |stats: &[(EngineStat, i64)]| {
        let stats = stats
            .iter()
            .map(|&(stat, by)| (Stat::Engine(stat), Number::from(Num::int(by))));
        ImportedModifier::adding(stats)
    };
    let given: BTreeMap<_, _> = stores.modifiers.iter().collect();
    let nothing = ImportedModifier::default();
    let speed = EngineStat::MoveSpeed;
    let acceleration = EngineStat::Acceleration;
    assert_eq!(
        given,
        BTreeMap::from([
            (
                &declared("basichumanlocomotorplus25_basichumanlocomotor"),
                &adds(&[(speed, 5)])
            ),
            (&declared(nuclear), &adds(&[(speed, 10)])),
            (&declared(nuclear_hurt), &adds(&[(speed, -3)])),
            (&declared("upgrade_nuclear"), &nothing),
            (&declared("upgrade_shoes"), &nothing),
            (
                &declared("upgrade_shoes_armor"),
                &ImportedModifier::tagged(&rules.names.armor_upgrade)
            ),
            (&declared(shoes), &adds(&[(speed, 5), (acceleration, 50)])),
            (&declared(shoes_hurt), &adds(&[(acceleration, -25)])),
        ])
    );
    let dropped = |object: &str, class: &str, cause| ImportLoss::UpgradeModule {
        object: object.to_owned(),
        class: class.to_owned(),
        cause,
    };
    assert_eq!(
        stores.losses.finish(),
        [
            dropped("Pilot", "ArmorUpgrade", UpgradeDropCause::NoUpgrade),
            dropped("Walker", "LocomotorSetUpgrade", UpgradeDropCause::Locomotor),
        ]
    );
}

/// A hall of a scalar of 1, a scalar of −0.5, a grant of the MOAB's science, a grant of a
/// science no file defines, and an unpause of no power, each by upgrade A; a ranger of the
/// unpauses of its capture, which starts paused, of its drop, which does not, and of its scan,
/// which starts paused and made no action, each by upgrade A.
#[test]
fn a_scalar_adds_to_the_scale_a_grant_starts_its_perk_an_unpause_its_recharge_and_a_cost_its_price()
{
    let module = |class: &str, field: &str| {
        format!(" Behavior = {class} M\n  TriggeredBy = Upgrade_A\n  {field}\n End\n")
    };
    let hall = [
        module("ExperienceScalarUpgrade", "AddXPScalar = 1.0"),
        module("ExperienceScalarUpgrade", "AddXPScalar = -0.5"),
        module("GrantScienceUpgrade", "GrantScience = SCIENCE_MOAB"),
        module("GrantScienceUpgrade", "GrantScience = SCIENCE_None"),
        module("UnpauseSpecialPowerUpgrade", ""),
        module(
            "CostModifierUpgrade",
            "EffectKindOf = VEHICLE\n  Percentage = -10%",
        ),
        module(
            "CostModifierUpgrade",
            "EffectKindOf = VEHICLE NOT_A_KIND\n  Percentage = -10%",
        ),
    ]
    .concat();
    let hall = format!("Object Hall\n{hall}End\n");
    let power = |class: &str, power: &str, paused: &str| {
        format!(" Behavior = {class} P\n  SpecialPowerTemplate = {power}\n  {paused}\n End\n")
    };
    let ranger = [
        power("SpecialAbility", "Capture", "StartsPaused = Yes"),
        power("OCLSpecialPower", "Drop", "StartsPaused = No"),
        power("OCLSpecialPower", "Scan", "StartsPaused = Yes"),
        module(
            "UnpauseSpecialPowerUpgrade",
            "SpecialPowerTemplate = Capture",
        ),
        module("UnpauseSpecialPowerUpgrade", "SpecialPowerTemplate = Drop"),
        module("UnpauseSpecialPowerUpgrade", "SpecialPowerTemplate = Scan"),
    ]
    .concat();
    let ranger = format!("Object Ranger\n{ranger}End\n");
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[&hall, &ranger]));
    rules.upgrades.read(b"Upgrade Upgrade_A\nEnd\n").unwrap();
    rules.sciences.read(b"Science SCIENCE_MOAB\nEnd\n").unwrap();
    rules.ranks.read(b"Rank 1\nEnd\n").unwrap();
    let mut names = ImportNames::default();
    for object in ["Hall", "Ranger"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let names = names.into_production().into_projectiles();
    let capture = declared("capture_ranger");
    let production = ProductionImport::powered(TypeName::named("ranger"), "Capture", capture);
    let combat = CombatImport::default();
    let veterancy = VeterancyImport::default();
    let sources = UpgradeSources {
        rules: &rules,
        production: &production,
        combat: &combat,
        veterancy: &veterancy,
    };
    let mut stores = Stores::default();
    let upgrades = UpgradeImport::convert(sources, &names, &mut stores).unwrap();
    // Each scalar a modifier of its own, that adds it to `xp_scale`, staying; the grant's starts
    // the action of its name, which gives its unit's player the science's perk, and the import
    // keeps the science for the perks' stage. The capture's unpause starts the action of its
    // modifier's name, which recharges the capture; the drop's converts to nothing, as no pause
    // waits for it; the scan's and the one of no power drop. A cost modifier's gives its unit's
    // player the modifier of its kinds and its share, which adds −10 % to the cost scale of its
    // player's vehicles; one of a kind the import does not read drops.
    let entry = |modifier: &str| UpgradeData {
        triggers: vec![declared("upgrade_a")],
        all: false,
        sources: NonZeroU32::MIN,
        conflicts: Vec::new(),
        when: None,
        below: None,
        stays: true,
        modifier: declared(modifier),
    };
    let [once, less, moab, cost] = [
        "upgrade_a_xp_1",
        "upgrade_a_xp_minus_0_5",
        "upgrade_a_science_moab",
        "upgrade_a_cost",
    ];
    let added = stores.additions.get(&TypeName::named("hall")).unwrap();
    assert_eq!(
        added.upgrades.as_ref().unwrap().0,
        [entry(once), entry(less), entry(moab), entry(cost)]
    );
    let vehicles = "cost_vehicle_minus_0_1";
    assert_eq!(
        stores.modifiers.of(cost),
        &ImportedModifier {
            player: Some(declared(vehicles)),
            ..ImportedModifier::default()
        }
    );
    // −10 % is the `f32` −0.100000001490116, 1677721.625 / 2^24, to the nearest bits, from one
    // refinery however many give it.
    let tenth = Num::from_bits(-1_677_722);
    let cost_scale = Stat::Engine(EngineStat::CostScale);
    assert_eq!(rules.names.cost_scale, cost_scale);
    assert_eq!(
        stores.modifiers.of(vehicles),
        &ImportedModifier {
            affects: Some(FilterData::parse("allies:vehicle").unwrap()),
            held_sources: Some(HeldSources::One),
            ..ImportedModifier::adding([(cost_scale, Number::from(tenth))])
        }
    );
    let scale =
        |by: Num| ImportedModifier::adding([(rules.names.xp_scale.clone(), Number::from(by))]);
    let half = Num::from_bits(-(1 << (Num::FRAC_BITS - 1)));
    assert_eq!(stores.modifiers.of(once), &scale(Num::ONE));
    assert_eq!(stores.modifiers.of(less), &scale(half));
    assert_eq!(
        stores.modifiers.of(moab),
        &ImportedModifier {
            start_action: Some(declared(moab)),
            ..ImportedModifier::default()
        }
    );
    assert_eq!(
        Toml::write(&upgrades.starts[&declared(moab)].table()),
        "kind = \"start\"\ntargeting = \"all\"\n\n[[on_resolve]]\nperk = \"science_moab\"\n"
    );
    assert_eq!(upgrades.sciences, ["SCIENCE_MOAB".to_owned()].into());
    let unpause = "capture_ranger_unpause";
    let added = stores.additions.get(&TypeName::named("ranger")).unwrap();
    assert_eq!(added.upgrades.as_ref().unwrap().0, [entry(unpause)]);
    // It recharges the capture and gives the tag the capture's cast tests.
    assert_eq!(
        stores.modifiers.of(unpause),
        &ImportedModifier {
            start_action: Some(declared(unpause)),
            ..ImportedModifier::tagged(&declared(unpause))
        }
    );
    assert_eq!(
        Toml::write(&upgrades.starts[&declared(unpause)].table()),
        "kind = \"start\"\ntargeting = \"all\"\n\n[[on_resolve]]\n\n[on_resolve.recharge]\n\
         actions = [\"capture_ranger\"]\n"
    );
    let dropped = |object: &str, class: &str, cause| ImportLoss::UpgradeModule {
        object: object.to_owned(),
        class: class.to_owned(),
        cause,
    };
    let unpause = "UnpauseSpecialPowerUpgrade";
    assert_eq!(
        stores.losses.finish(),
        [
            dropped("Hall", "GrantScienceUpgrade", UpgradeDropCause::NoScience),
            dropped("Hall", unpause, UpgradeDropCause::NoPower),
            dropped("Hall", "CostModifierUpgrade", UpgradeDropCause::Kinds),
            dropped("Ranger", unpause, UpgradeDropCause::NoPower),
        ]
    );
}

#[test]
fn a_gatherers_boost_adds_to_its_supply_bonus_while_its_player_holds_its_upgrade() {
    let gatherer = |class: &str, boost: i32| {
        format!(" Behavior = {class} M\n  MaxBoxes = 1\n  UpgradedSupplyBoost = {boost}\n End\n")
    };
    let objects = [
        ("Worker", gatherer("WorkerAIUpdate", 8)),
        ("Lazy", gatherer("WorkerAIUpdate", -2)),
        ("Chinook", gatherer("ChinookAIUpdate", 60)),
        ("Truck", gatherer("SupplyTruckAIUpdate", 5)),
        ("Idle", gatherer("WorkerAIUpdate", 8)),
    ]
    .map(|(name, module)| format!("Object {name}\n{module}End\n"));
    let objects = objects.iter().map(String::as_str).collect::<Vec<_>>();
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&objects));
    rules
        .upgrades
        .read(b"Upgrade Upgrade_GLAWorkerShoes\nEnd\n")
        .unwrap();
    let mut names = ImportNames::default();
    for object in ["Worker", "Lazy", "Chinook", "Truck", "Idle"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let names = names.into_production().into_projectiles();
    // Each but the idle worker gathers.
    let mut production = ProductionImport::default();
    for gatherer in ["worker", "lazy", "chinook", "truck"] {
        let gather = declared(&format!("gather_{gatherer}"));
        (production.supply.gathers).insert(gather, ImportedGather::of_box());
    }
    let combat = CombatImport::default();
    let veterancy = VeterancyImport::default();
    let sources = UpgradeSources {
        rules: &rules,
        production: &production,
        combat: &combat,
        veterancy: &veterancy,
    };
    let mut stores = Stores::default();
    UpgradeImport::convert(sources, &names, &mut stores).unwrap();
    // The worker's boost holds while its player holds the shoes, a modifier that adds its 8 to
    // the supply bonus, and the shoes are an upgrade.
    let shoes = declared("upgrade_glaworkershoes");
    let modifier = "upgrade_glaworkershoes_supply_8";
    let added = stores.additions.get(&TypeName::named("worker")).unwrap();
    let entry = UpgradeData {
        triggers: vec![shoes.clone()],
        all: false,
        sources: NonZeroU32::MIN,
        conflicts: Vec::new(),
        when: None,
        below: None,
        stays: false,
        modifier: declared(modifier),
    };
    assert_eq!(added.upgrades.as_ref().unwrap().0, [entry]);
    let eight = (rules.names.supply_bonus.clone(), Number::from(8));
    assert_eq!(
        stores.modifiers.of(modifier),
        &ImportedModifier::adding([eight])
    );
    assert_eq!(
        stores.modifiers.of(shoes.as_str()),
        &ImportedModifier::default()
    );
    // The truck's class names no upgrade, and the idle worker gathers nothing: neither gains an
    // entry. A boost below 0 drops, as does the Chinook's, whose Supply Lines no file defines.
    for none in ["truck", "idle", "lazy", "chinook"] {
        let added = stores.additions.get(&TypeName::named(none));
        assert_eq!(
            added.and_then(|added| added.upgrades.as_ref()),
            None,
            "{none}"
        );
    }
    let dropped = |object: &str, cause| ImportLoss::UpgradeModule {
        object: object.to_owned(),
        class: "UpgradedSupplyBoost".to_owned(),
        cause,
    };
    assert_eq!(
        stores.losses.finish(),
        [
            dropped("Chinook", UpgradeDropCause::NoUpgrade),
            dropped("Lazy", UpgradeDropCause::BadNumber),
        ]
    );
}

#[test]
fn a_removal_purges_its_upgrades_first_and_a_replace_spawns_its_object_in_its_place() {
    let worker = "Object Worker\n Behavior = CommandSetUpgrade M1\n  TriggeredBy = Upgrade_Fake\n  \
                  RemovesUpgrades = Upgrade_Real Upgrade_Nowhere\n  CommandSet = FakeSet\n End\n \
                  Behavior = CommandSetUpgrade M2\n  TriggeredBy = Upgrade_Real\n  \
                  RemovesUpgrades = Upgrade_Fake Upgrade_Real\n  CommandSet = RealSet\n End\nEnd\n";
    let fake = "Object Fake\n Behavior = ReplaceObjectUpgrade M1\n  TriggeredBy = Upgrade_Become\n  \
                ReplaceObject = Real\n End\n Behavior = ReplaceObjectUpgrade M2\n  \
                TriggeredBy = Upgrade_Become\n  ReplaceObject = Nothing\n End\n \
                Behavior = ReplaceObjectUpgrade M3\n  TriggeredBy = Upgrade_Become\n End\nEnd\n";
    let real = "Object Real\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[worker, fake, real]));
    for upgrade in ["Upgrade_Fake", "Upgrade_Real", "Upgrade_Become"] {
        let text = format!("Upgrade {upgrade}\nEnd\n");
        rules.upgrades.read(text.as_bytes()).unwrap();
    }
    let mut names = ImportNames::default();
    for object in ["Worker", "Fake", "Real"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let names = names.into_production().into_projectiles();
    let production = ProductionImport::default();
    let combat = CombatImport::default();
    let veterancy = VeterancyImport::default();
    let sources = UpgradeSources {
        rules: &rules,
        production: &production,
        combat: &combat,
        veterancy: &veterancy,
    };
    let mut stores = Stores::default();
    let upgrades = UpgradeImport::convert(sources, &names, &mut stores).unwrap();
    // The fake set's start purges the real set's upgrade, and none no file defines; the real
    // set's purges both, the fake's first, as the module lists them.
    let started = |modifier: &str| stores.modifiers.of(modifier).start_action.clone();
    let start = |modifier: &str| Toml::write(&upgrades.starts[&declared(modifier)].table());
    let purges = |modifiers: &[&str]| {
        let purges = modifiers.iter().map(|modifier| {
            format!("\n[[on_resolve]]\n\n[on_resolve.purge]\nmodifier = \"{modifier}\"\n")
        });
        format!(
            "kind = \"start\"\ntargeting = \"all\"\n{}",
            purges.collect::<String>()
        )
    };
    for (modifier, purged) in [
        ("upgrade_fake_commandset", &["upgrade_real"][..]),
        ("upgrade_real_commandset", &["upgrade_fake", "upgrade_real"]),
    ] {
        assert_eq!(started(modifier), Some(declared(modifier)), "{modifier}");
        assert_eq!(start(modifier), purges(purged), "{modifier}");
    }
    // The fake's replace, named after its type, spawns the real one in its place; a replace of
    // an object no file defines, and one of none, drop.
    let replace = "real_replace";
    let added = stores.additions.get(&TypeName::named("fake")).unwrap();
    let modifiers: Vec<_> = (added.upgrades.as_ref().unwrap().0.iter())
        .map(|entry| entry.modifier.clone())
        .collect();
    assert_eq!(modifiers, [declared(replace)]);
    assert_eq!(started(replace), Some(declared(replace)));
    assert_eq!(
        start(replace),
        "kind = \"start\"\ntargeting = \"all\"\n\n[[on_resolve]]\n\n[on_resolve.replace]\n\
         unit_type = \"real\"\n"
    );
    let dropped = |cause| ImportLoss::UpgradeModule {
        object: "Fake".to_owned(),
        class: "ReplaceObjectUpgrade".to_owned(),
        cause,
    };
    assert_eq!(
        stores.losses.finish(),
        [dropped(UpgradeDropCause::NoReplacement),]
    );
}
