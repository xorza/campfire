use std::collections::BTreeMap;

use campfire_values::Share;

use super::*;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::modifiers::mode_modifiers::ModeModifiers;
use crate::zero_hour::samples::declared;
use crate::zero_hour::types::import_names::ImportNames;

/// A barracks that regenerates; an ambulance that heals infantry 4 a second and vehicles but
/// aircraft 5 a second within 100, not itself; a technical that heals itself 2 a second once
/// `Upgrade_GLAJunkRepair` is held, but while `Upgrade_Gone`, which no file defines, is; a mine
/// that heals 2 each 5 s from 15 s after its last damage until its maker goes; a unit that heals 2
/// a second from 1 s after its last damage and 6 a second about it within 50, whose delay a radius
/// ignores; a hospital that heals its whole player's infantry 2 a second; a warehouse that heals 5
/// each 500 ms from 3 s after its last damage; a hole that heals 0.5 % of its most life a second;
/// and the heals the import drops: a warehouse's of 2.5, a hole's of a share no number holds,
/// that unit's second of another start delay, one that never starts, one of two kinds, and one of no file's trigger; a
/// marker's single burst, the power's; a dozer that repairs 2 % a second and searches within 150
/// after 5,000 ms idle, a worker that repairs 3 % and does not search, and a dozer whose repair of
/// 150 % the import drops; a war factory whose dock heals a vehicle whole in 5 s at its model's
/// `DockAction` inside its box, a yard and a ring whose `DockAction` lies outside and inside their
/// bodies, a pad whose dock of no time heals one in a frame at its body, one of 0 that heals one at
/// once, and a pad of a time below 0 the import drops.
const HEALS: &str = "Object Barracks
  KindOf = STRUCTURE
  Behavior = BaseRegenerateUpdate ModuleTag_01
  End
End
Object Ambulance
  KindOf = VEHICLE
  Behavior = AutoHealBehavior ModuleTag_01
    HealingAmount = 4
    HealingDelay = 1000
    Radius = 100.0
    StartsActive = Yes
    KindOf = INFANTRY
  End
  Behavior = AutoHealBehavior ModuleTag_02
    HealingAmount = 5
    HealingDelay = 1000
    Radius = 100.0
    StartsActive = Yes
    KindOf = VEHICLE
    ForbiddenKindOf = AIRCRAFT
    SkipSelfForHealing = Yes
  End
End
Object Technical
  KindOf = VEHICLE
  Behavior = AutoHealBehavior ModuleTag_01
    HealingAmount = 2
    HealingDelay = 1000
    TriggeredBy = Upgrade_GLAJunkRepair
    ConflictsWith = Upgrade_Gone
  End
End
Object Hospital
  KindOf = STRUCTURE
  Behavior = AutoHealBehavior ModuleTag_01
    HealingAmount = 2
    HealingDelay = 1000
    AffectsWholePlayer = Yes
    StartsActive = Yes
    KindOf = INFANTRY
  End
End
Object Mine
  KindOf = STRUCTURE
  Behavior = AutoHealBehavior ModuleTag_01
    StartsActive = Yes
    HealingAmount = 2
    HealingDelay = 5000
    StartHealingDelay = 15000
  End
  Behavior = MinefieldBehavior ModuleTag_02
    Regenerates = Yes
  End
End
Object Twice
  KindOf = VEHICLE
  Behavior = AutoHealBehavior ModuleTag_01
    StartsActive = Yes
    HealingAmount = 2
    HealingDelay = 1000
    StartHealingDelay = 1000
  End
  Behavior = AutoHealBehavior ModuleTag_02
    StartsActive = Yes
    HealingAmount = 4
    HealingDelay = 1000
    StartHealingDelay = 2000
  End
  Behavior = AutoHealBehavior ModuleTag_03
    StartsActive = Yes
    HealingAmount = 6
    HealingDelay = 1000
    StartHealingDelay = 3000
    Radius = 50.0
    KindOf = INFANTRY
  End
End
Object Warehouse
  KindOf = STRUCTURE
  Behavior = SupplyWarehouseCripplingBehavior ModuleTag_01
    SelfHealSupression = 3000
    SelfHealDelay = 500
    SelfHealAmount = 5
  End
End
Object Halfway
  KindOf = STRUCTURE
  Behavior = SupplyWarehouseCripplingBehavior ModuleTag_01
    SelfHealAmount = 2.5
  End
End
Object Hole
  KindOf = STRUCTURE
  Behavior = RebuildHoleBehavior ModuleTag_01
    HoleHealthRegen%PerSecond = 0.5%
  End
End
Object Pit
  KindOf = STRUCTURE
  Behavior = RebuildHoleBehavior ModuleTag_01
    HoleHealthRegen%PerSecond = 1e30%
  End
End
Object Idle
  KindOf = VEHICLE
  Behavior = AutoHealBehavior ModuleTag_01
    HealingAmount = 2
    HealingDelay = 1000
  End
End
Object Wide
  KindOf = VEHICLE
  Behavior = AutoHealBehavior ModuleTag_01
    HealingAmount = 2
    HealingDelay = 1000
    Radius = 50.0
    StartsActive = Yes
    KindOf = INFANTRY VEHICLE
  End
End
Object Lost
  KindOf = VEHICLE
  Behavior = AutoHealBehavior ModuleTag_01
    HealingAmount = 2
    HealingDelay = 1000
    TriggeredBy = Upgrade_Gone
  End
End
Object Marker
  KindOf = VEHICLE
  Behavior = AutoHealBehavior ModuleTag_01
    HealingAmount = 300
    HealingDelay = 1
    Radius = 100.0
    StartsActive = Yes
    KindOf = VEHICLE
    SingleBurst = Yes
  End
End
Object Dozer
  KindOf = VEHICLE DOZER
  Behavior = DozerAIUpdate ModuleTag_01
    RepairHealthPercentPerSecond = 2%
    BoredTime = 5000
    BoredRange = 150
  End
End
Object Worker
  KindOf = INFANTRY DOZER
  Behavior = WorkerAIUpdate ModuleTag_01
    RepairHealthPercentPerSecond = 3%
  End
End
Object Overdozer
  KindOf = VEHICLE DOZER
  Behavior = DozerAIUpdate ModuleTag_01
    RepairHealthPercentPerSecond = 150%
  End
End
Object Factory
  KindOf = STRUCTURE REPAIR_PAD
  Geometry = BOX
  GeometryMajorRadius = 40
  GeometryMinorRadius = 50
  Behavior = RepairDockUpdate ModuleTag_01
    TimeForFullHeal = 5000
    NumberApproachPositions = 5
  End
End
Object Yard
  KindOf = STRUCTURE REPAIR_PAD
  Geometry = BOX
  GeometryMajorRadius = 10
  GeometryMinorRadius = 10
  Behavior = RepairDockUpdate ModuleTag_01
    TimeForFullHeal = 5000
  End
End
Object Ring
  KindOf = STRUCTURE REPAIR_PAD
  Geometry = CYLINDER
  GeometryMajorRadius = 20
  Behavior = RepairDockUpdate ModuleTag_01
    TimeForFullHeal = 5000
  End
End
Object Pad
  KindOf = STRUCTURE REPAIR_PAD
  Behavior = RepairDockUpdate ModuleTag_01
  End
End
Object ZeroPad
  KindOf = STRUCTURE REPAIR_PAD
  Behavior = RepairDockUpdate ModuleTag_01
    TimeForFullHeal = 0
  End
End
Object BadPad
  KindOf = STRUCTURE REPAIR_PAD
  Behavior = RepairDockUpdate ModuleTag_01
    TimeForFullHeal = -1
  End
End
Object FarPad
  KindOf = STRUCTURE REPAIR_PAD
  Behavior = RepairDockUpdate ModuleTag_01
    TimeForFullHeal = 4294967296
  End
End
";

/// The factory's, the yard's and the ring's `DockAction` bones on the ground in their frames, the
/// game's axes.
const FACTORY_DOCK: [f32; 2] = [30.0, -5.0];
const RING_DOCK: [f32; 2] = [6.0, -8.0];

/// The rules of `HEALS`, the entries of the upgrades its import gave each type, its struck
/// modifier, the repair and the dock it gave each, the modifiers it gave the mode, what it
/// dropped, and its result.
#[derive(Debug)]
struct Heals {
    rules: ZeroHourRules,
    upgrades: BTreeMap<TypeName, Vec<UpgradeData>>,
    struck: BTreeMap<TypeName, DeclaredName>,
    repairs: BTreeMap<TypeName, RepairData>,
    docks: BTreeMap<TypeName, DockData>,
    modifiers: ModeModifiers,
    losses: Vec<ImportLoss>,
    import: HealImport,
}

/// The heals of `HEALS`, of game data of a base's regeneration of `share` a second after
/// `delay_ms`.
fn heals(share: f32, delay_ms: f32) -> Result<Heals, ZeroHourError> {
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[HEALS]));
    rules
        .upgrades
        .read(b"Upgrade Upgrade_GLAJunkRepair\nEnd\n")
        .unwrap();
    rules.game_data.base_regen_share = share;
    rules.game_data.base_regen_ms = delay_ms;
    let mut names = ImportNames::default();
    for object in [
        "Barracks",
        "Ambulance",
        "Technical",
        "Hospital",
        "Mine",
        "Twice",
        "Warehouse",
        "Halfway",
        "Hole",
        "Pit",
        "Idle",
        "Wide",
        "Lost",
        "Marker",
        "Dozer",
        "Worker",
        "Overdozer",
        "Factory",
        "Yard",
        "Ring",
        "Pad",
        "ZeroPad",
        "BadPad",
        "FarPad",
    ] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let names = names.into_production().into_projectiles();
    let mut stores = Stores::default();
    for (name, bone) in [
        ("factory", FACTORY_DOCK),
        ("yard", FACTORY_DOCK),
        ("ring", RING_DOCK),
    ] {
        stores.additions.type_mut(&TypeName::named(name)).dock = Some(bone);
    }
    let import = HealImport::convert(&rules, &names, &mut stores)?;
    let upgrades = (stores.additions.iter())
        .filter_map(|(name, added)| Some((name.clone(), added.upgrades.clone()?.0)))
        .collect();
    let struck = (stores.additions.iter())
        .filter_map(|(name, added)| Some((name.clone(), added.struck.clone()?)))
        .collect();
    let repairs = (stores.additions.iter())
        .filter_map(|(name, added)| Some((name.clone(), added.repair.clone()?)))
        .collect();
    let docks = (stores.additions.iter())
        .filter_map(|(name, added)| Some((name.clone(), added.repair_dock.clone()?)))
        .collect();
    Ok(Heals {
        rules,
        upgrades,
        struck,
        repairs,
        docks,
        modifiers: stores.modifiers,
        losses: stores.losses.finish(),
        import,
    })
}

#[test]
fn each_heal_over_time_is_regen_by_an_upgrade_of_its_type_and_a_base_waits_while_struck() {
    let Heals {
        rules,
        upgrades,
        struck,
        repairs,
        docks,
        modifiers,
        losses,
        import,
    } = heals(0.003, 3000.0).unwrap();
    let names = &rules.names;
    // The barracks regenerates while built and not struck, by an entry of no trigger; the
    // ambulance's two auras are entries of no trigger, as each starts active; the technical's
    // heal is its trigger's, of none of the conflict no file defines.
    // An entry of no trigger is one of all of none, which every unit meets.
    let entry = |triggers: &[&str], modifier| UpgradeData {
        triggers: triggers.iter().map(|name| declared(name)).collect(),
        all: false,
        sources: NonZeroU32::MIN,
        conflicts: Vec::new(),
        when: None,
        below: None,
        stays: false,
        modifier: declared(modifier),
    };
    let base = UpgradeData {
        conflicts: vec![declared("struck")],
        when: Some(names.built.clone()),
        ..entry(&[], "base_regen")
    };
    assert_eq!(
        upgrades,
        BTreeMap::from([
            (
                TypeName::named("ambulance"),
                vec![
                    entry(&[], "ambulance_heal_1"),
                    entry(&[], "ambulance_heal_2")
                ]
            ),
            (TypeName::named("barracks"), vec![base]),
            (
                TypeName::named("hospital"),
                vec![entry(&[], "hospital_heal_1")]
            ),
            (TypeName::named("hole"), vec![entry(&[], "regen_hole")]),
            (
                TypeName::named("mine"),
                vec![UpgradeData {
                    conflicts: vec![declared("struck_15000")],
                    when: Some(names.unorphaned.clone()),
                    ..entry(&[], "heal_2_per_5000")
                }]
            ),
            (
                TypeName::named("technical"),
                vec![entry(&["upgrade_glajunkrepair"], "heal_2_per_1000")]
            ),
            (
                TypeName::named("warehouse"),
                vec![UpgradeData {
                    conflicts: vec![declared("struck_3000")],
                    ..entry(&[], "heal_5_per_500")
                }]
            ),
            (
                TypeName::named("twice"),
                vec![
                    UpgradeData {
                        conflicts: vec![declared("struck_1000")],
                        ..entry(&[], "heal_2_per_1000")
                    },
                    entry(&[], "twice_heal_3"),
                ]
            ),
        ])
    );
    // The mine's struck modifier holds 15,000 ms, 450 frames, after each damage that takes its
    // life, the twice-healing unit's 1,000 ms, 30 frames, and the warehouse's 3,000 ms, 90 frames;
    // no other type holds one.
    assert_eq!(
        struck,
        BTreeMap::from([
            (TypeName::named("mine"), declared("struck_15000")),
            (TypeName::named("twice"), declared("struck_1000")),
            (TypeName::named("warehouse"), declared("struck_3000")),
        ])
    );
    for (name, ms) in [
        ("struck_15000", 15_000),
        ("struck_1000", 1000),
        ("struck_3000", 3000),
    ] {
        assert_eq!(
            modifiers.of(name),
            &ImportedModifier {
                duration_ms: Some(Number::from(ms)),
                ..ImportedModifier::default()
            },
            "{name}"
        );
    }
    assert_eq!(
        modifiers.of("twice_heal_3"),
        &ImportedModifier {
            aura: Some(ImportedAura {
                radius: Number::from(Num::int(50)),
                affects: FilterData::parse("allies:infantry").unwrap(),
                spares_source: false,
                modifier: declared("heal_6_per_1000"),
            }),
            ..ImportedModifier::default()
        }
    );
    // A heal adds its amount over its delay of 30 frames a second to the life regained, from one
    // healer at a time; an aura holds it on the allies of its kind within 100 m, the vehicles'
    // but aircraft and but the ambulance itself.
    let heal = |amount| ImportedModifier {
        held_sources: Some(HeldSources::One),
        ..ImportedModifier::adding([(names.life_regen.clone(), Number::from(Num::int(amount)))])
    };
    let aura = |affects: &str, spares_source, modifier: &str| ImportedModifier {
        aura: Some(ImportedAura {
            radius: Number::from(Num::int(100)),
            affects: FilterData::parse(affects).unwrap(),
            spares_source,
            modifier: declared(modifier),
        }),
        ..ImportedModifier::default()
    };
    assert_eq!(
        modifiers.of("ambulance_heal_1"),
        &aura("allies:infantry", false, "heal_4_per_1000")
    );
    assert_eq!(
        modifiers.of("ambulance_heal_2"),
        &aura("allies:vehicle:!aircraft", true, "heal_5_per_1000")
    );
    for (name, amount) in [
        ("heal_2_per_1000", 2),
        ("heal_4_per_1000", 4),
        ("heal_5_per_1000", 5),
        ("heal_6_per_1000", 6),
        // The warehouse's 5 each 500 ms is 10 a second.
        ("heal_5_per_500", 10),
    ] {
        assert_eq!(modifiers.of(name), &heal(amount), "{name}");
    }
    // The hole regains 0.5 % of its most life a second, the game's `f32` of it, whatever its
    // damage.
    let share = game_float::to_num(0.005).unwrap();
    assert_eq!(
        modifiers.of("regen_hole"),
        &ImportedModifier::adding([(names.life_regen_share.clone(), Number::from(share))])
    );
    // The base regains 0.3 % of its most life a second, the game's `f32` of it, and a damage
    // holds it off for 3,000 ms, 90 frames, which the mode's combat names.
    let share = game_float::to_num(0.003).unwrap();
    assert_eq!(
        modifiers.of("base_regen"),
        &ImportedModifier::adding([(names.life_regen_share.clone(), Number::from(share))])
    );
    assert_eq!(
        modifiers.of("struck"),
        &ImportedModifier {
            duration_ms: Some(Number::from(3000)),
            ..ImportedModifier::default()
        }
    );
    assert_eq!(import.struck, Some(declared("struck")));
    assert_eq!(
        modifiers.of("upgrade_glajunkrepair"),
        &ImportedModifier::default()
    );
    // The mine's 2 each 5,000 ms is 0.4 a second.
    assert_eq!(
        modifiers.of("heal_2_per_5000"),
        &ImportedModifier {
            held_sources: Some(HeldSources::One),
            ..ImportedModifier::adding([(
                names.life_regen.clone(),
                Number::from(Num::int(2).checked_div_int(5, Rounding::Floor).unwrap()),
            )])
        }
    );
    // The hospital gives its player the heal of 2 a second on its infantry, from each hospital
    // (09-zero-hour.md, The whole player's heal is a given modifier).
    assert_eq!(
        modifiers.of("hospital_heal_1"),
        &ImportedModifier {
            player: Some(declared("hospital_heal_1_player")),
            ..ImportedModifier::default()
        }
    );
    assert_eq!(
        modifiers.of("hospital_heal_1_player"),
        &ImportedModifier {
            affects: Some(FilterData::parse("allies:infantry").unwrap()),
            ..ImportedModifier::adding([(names.life_regen.clone(), Number::from(Num::int(2)))])
        }
    );
    assert_eq!(modifiers.iter().len(), 18);
    // A dozer repairs 2 % of its target's most life a second, an allied or a neutral structure,
    // from 10 m: the game's `f32` of 0.02, 0.0199999995…, is 20,000,000 billionths to the
    // nearest. Idle, it searches within 150 m from the end of the 151st frame, past its 150
    // frames of `BoredTime`, ⌊151 × 100 / 3⌋ = 5,033 ms. A worker of no `BoredRange` repairs 3 %,
    // the `f32` 0.0299999993…, 29,999,999 billionths, and never searches.
    let repair = |billionths, idle| RepairData {
        share: Some(Share::billionths(billionths).unwrap()),
        amount: None,
        targets: vec![
            FilterData::parse("allies:structure").unwrap(),
            FilterData::parse("neutrals:structure").unwrap(),
        ],
        reach: Distance::new(Num::int(10)).unwrap(),
        idle,
    };
    let searches = RepairIdleData {
        ms: 5033,
        range: Distance::new(Num::int(150)).unwrap(),
    };
    assert_eq!(
        repairs,
        BTreeMap::from([
            (TypeName::named("dozer"), repair(20_000_000, Some(searches))),
            (TypeName::named("worker"), repair(29_999_999, None)),
        ])
    );
    // The factory docks the allied vehicles but aircraft within 10 m of its `DockAction`, turned
    // into the engine's frame, and heals one whole over its 5,000 ms. Its bone at (30, −5) lies
    // inside its box of ±40 by ±50, 10 m from its side along x and 45 m along y, so it docks at
    // (40, −5) on the nearer side; the yard's same bone lies outside its box of ±10 and stays; the
    // ring's at (6, −8), 10 m from its middle, inside its radius of 20, goes out along its line to
    // (12, −16). The pad of no time heals over a frame's 33.3 ms, 33 to the nearest, and the pad
    // of 0 over 1 ms, each at its body.
    let dock = |ms, point| DockData {
        filter: FilterData::parse("allies:vehicle:!aircraft").unwrap(),
        ms: NonZeroU32::new(ms).unwrap(),
        reach: Distance::new(Num::int(10)).unwrap(),
        point,
    };
    assert_eq!(
        docks,
        BTreeMap::from([
            (
                TypeName::named("factory"),
                dock(5000, exit_points::frame([40.0, -5.0]))
            ),
            (TypeName::named("pad"), dock(33, None)),
            (
                TypeName::named("ring"),
                dock(5000, exit_points::frame([12.0, -16.0]))
            ),
            (
                TypeName::named("yard"),
                dock(5000, exit_points::frame(FACTORY_DOCK))
            ),
            (TypeName::named("zeropad"), dock(1, None)),
        ])
    );
    assert!(exit_points::frame(FACTORY_DOCK).is_some());
    assert!(exit_points::frame([40.0, -5.0]).is_some());
    assert!(exit_points::frame([12.0, -16.0]).is_some());
    // The heals of a whole number's half, of a second start delay, of no start, of two kinds and
    // of no file's trigger drop, and the warehouse's that heals from its spawn is a loss, as the repair of more than the whole life a second and the dock of a
    // time below 0 do; the marker's burst is the power's, and no loss.
    let dropped = |object: &str, cause| ImportLoss::Heal(Dropped::of(object, cause));
    let mut losses = losses;
    losses.sort();
    let mut expected = vec![
        dropped("Warehouse", HealDropCause::SelfHealStart),
        dropped("Halfway", HealDropCause::BadNumber),
        dropped("Pit", HealDropCause::BadNumber),
        dropped("Twice", HealDropCause::StartDelays),
        dropped("Idle", HealDropCause::Inactive),
        dropped("Wide", HealDropCause::Kinds),
        dropped("Lost", HealDropCause::NoUpgrade),
        dropped("Overdozer", HealDropCause::BadNumber),
        dropped("BadPad", HealDropCause::BadNumber),
        // 2³² ms, the least time past a u32.
        dropped("FarPad", HealDropCause::BadNumber),
    ];
    expected.sort();
    assert_eq!(losses, expected);
}

#[test]
fn a_game_of_no_base_regeneration_gives_no_struck_modifier_and_a_bad_number_fails() {
    // A share of 0 regenerates no building, so the mode's combat names no struck modifier, and
    // the other heals, the hospital's two and the hole's among them, stand as they are.
    let Heals {
        upgrades,
        modifiers,
        import,
        ..
    } = heals(0.0, 3000.0).unwrap();
    assert_eq!(import.struck, None);
    assert!(!upgrades.contains_key(&TypeName::named("barracks")));
    assert!(upgrades.contains_key(&TypeName::named("ambulance")));
    assert_eq!(modifiers.iter().len(), 16);
    // A share past what a `Num` holds, or a delay below 0, fails the import.
    for (share, delay) in [(f32::INFINITY, 3000.0), (0.003, -1.0)] {
        assert!(matches!(heals(share, delay), Err(ZeroHourError::BaseRegen)));
    }
}
