use std::num::{NonZeroU8, NonZeroU16, NonZeroU32};

use campfire_actions::{ChannelData, ChannelPaysData, SpawnScatter};
use campfire_airfields::{AirfieldPlace, ApproachData, RunEdge, RunEnd, RunwayData};
use campfire_client_files::{PanelButton, PanelCommand, PanelPlace, PanelPlaces, PanelUpgrade};
use campfire_codec::Toml;
use campfire_interaction::{EnterData, FireData, RiderCount, UseData};
use campfire_math::Distance;
use campfire_production::{
    DriveData, DriveFastData, DrivenData, DropOffData, EmptyNode, FramePoint, GatherData,
    GatherDock, NodeData, PlaceData, RebuildData, SpawnsData,
};
use campfire_projectiles::{
    FallDrag, FreeFallData, ProjectileData, ProjectileFlightData, ProjectileHits,
};
use campfire_stats::{UpgradeData, UpgradesData};
use campfire_units::{Stick, Tether};
use campfire_values::{AnyOf, FilterTag, RelationSet, Scalar, Stat, TagFilterData};
use campfire_vision::SpyData;

use super::*;
use crate::zero_hour::error::NameSpace;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::locomotor_ini::samples::LOCOMOTORS;
use crate::zero_hour::format::ini::object_ini::ini_build::IniBuild;
use crate::zero_hour::format::ini::object_ini::{ObjectFiles, ObjectIni};
use crate::zero_hour::format::ini::weapon_ini::WeaponIni;
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;
use crate::zero_hour::loss::hole_drop_cause::HoleDropCause;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::loss::variation_drop_cause::VariationDropCause;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::samples::{declared, text_id};
use crate::zero_hour::stages::combat_import::CombatImport;
use crate::zero_hour::stages::production_import::ability_cast::{
    AbilityEffect, AbilityKind, EffectCase, Persistence, Spending,
};
use crate::zero_hour::stages::production_import::faction_base::BaseSources;
use crate::zero_hour::stages::production_import::faction_base::FactionBase;
use crate::zero_hour::stages::production_import::power_cast::{
    BlastSpawn, PowerNames, PowerReload,
};
use crate::zero_hour::stages::production_import::power_landing::{Landing, PowerLanding};
use crate::zero_hour::stages::production_import::power_level::PowerLevel;
use crate::zero_hour::stages::production_import::power_spawn::{
    PowerSpawn, SpawnShape, SpawnedUnits,
};
use crate::zero_hour::stages::production_import::power_steal::PowerSteal;
use crate::zero_hour::stages::production_import::power_strike::{
    StrikeDive, StrikeDrops, StrikeFire, StrikeFormation, StrikeOrbit, StrikeRun, StrikeSecond,
    StrikeStrafe,
};
use crate::zero_hour::stages::skirmish_start::FactionStart;
use crate::zero_hour::stages::supply_import::ImportedGather;
use crate::zero_hour::types::airfield_bones::{AirfieldBones, PlaceBones};
use crate::zero_hour::types::area_write::AreaWrite;
use crate::zero_hour::types::import_names::ImportNames;
use crate::zero_hour::types::imported_type::ImportedType;
use crate::zero_hour::types::stores::Stores;
use crate::zero_hour::types::weapon_switch::WeaponSwitch;

/// A production's import of the types `names` holds, and what it gave them and dropped.
#[derive(Debug)]
struct Produced {
    import: ProductionImport,
    stores: Stores,
    /// The unit types placed and made, in the order of their names.
    types: Vec<TypeName>,
}

impl Produced {
    /// The production of `rules` from the types of `names`, of the points `additions` gives.
    fn of<'r>(rules: &'r ZeroHourRules, names: ImportNames<'r>, additions: Additions) -> Self {
        let mut names = names.into_production();
        let mut stores = Stores {
            additions,
            ..Stores::default()
        };
        let cx = ProductionCx {
            rules,
            names: &mut names,
            stores: &mut stores,
        };
        let import = ProductionImport::of(cx, &BTreeSet::new()).unwrap();
        let types = names.typed_objects().into_iter().map(|typed| typed.name);
        Self {
            import,
            stores,
            types: types.collect(),
        }
    }

    /// What it gave the type of `name`, or none.
    fn added(&self, name: &TypeName) -> TypeAdditions {
        self.stores.additions.get(name).cloned().unwrap_or_default()
    }
}

#[test]
fn a_factions_base_is_what_its_start_builds_and_trains_once_each_but_its_faction_building() {
    // The dozer builds the center, which the start already holds, the barracks twice, by two
    // buttons, and gathers, which makes nothing; the worker the barracks again and the factory,
    // and the fake, which its upgraded set alone builds, so its start does not.
    // The center trains the dozer, the barracks the ranger, the dozer again and the mortar, the
    // factory the tank, the truck, which gathers, the scout, the technical, the mob, which leads
    // rangers, and the rabble, whose rangers act on their own: the base is the barracks and the
    // factory, and the dozer, the ranger, the mortar, the tank, the truck, the scout, the
    // technical, the mob and the rabble, in that order (09-zero-hour.md, A base start); its army
    // the ranger, the tank, the technical and the mob, which neither build nor gather and a
    // weapon arms, the mob's by its rangers (09-zero-hour.md, A leader of armed spawns is
    // armed), but the scout, of no weapon, the mortar, whose weapon dropped, and the rabble,
    // whose rangers fight in no place of its; its gatherers the dozer and the truck; and its
    // drop-offs the center and the factory, which take a load. The factory's sniper needs a perk
    // the faction does not start with.
    let name = declared;
    let train = |unit: &str| ImportedAction {
        keys: ActionKeys::new(Targeting::None),
        made: MadeSection::Train(TrainData {
            unit_type: name(unit),
            requires: None,
            at_place: false,
        }),
    };
    let needing = |unit: &str, modifier: &str| {
        let mut needing = train(unit);
        if let MadeSection::Train(train) = &mut needing.made {
            train.requires = Some(RequiresData {
                units: Vec::new(),
                modifiers: vec![name(modifier)],
            });
        }
        needing
    };
    let build = |unit: &str| ImportedAction {
        keys: ActionKeys::new(Targeting::Point),
        made: MadeSection::Build(BuildData {
            unit_type: name(unit),
            requires: None,
            construct: ConstructData::Builder,
            start: BuildStart::Order,
            start_life: None,
            cancel_refund: None,
            placement: None,
            life_ms: None,
        }),
    };
    let mut import = ProductionImport::default();
    let mut additions = Additions::default();
    for (id, action) in [
        ("build_center", build("center")),
        ("build_barracks", build("barracks")),
        ("raise_barracks", build("barracks")),
        ("build_factory", build("factory")),
        ("build_fake", build("fake")),
        ("train_dozer", train("dozer")),
        ("train_ranger", train("ranger")),
        ("train_tank", train("tank")),
        ("train_truck", train("truck")),
        ("train_mortar", train("mortar")),
        ("train_scout", train("scout")),
        ("train_sniper", needing("sniper", "science_sniping")),
        ("train_technical", train("technical")),
        ("train_mob", train("mob")),
        ("train_rabble", train("rabble")),
    ] {
        import.actions.insert(name(id), action);
    }
    for (producer, ids) in [
        (
            "dozer",
            &["build_center", "build_barracks", "gather", "raise_barracks"][..],
        ),
        ("worker", &["build_barracks", "build_factory", "build_fake"]),
        ("center", &["train_dozer"]),
        ("barracks", &["train_ranger", "train_dozer", "train_mortar"]),
        (
            "factory",
            &[
                "train_tank",
                "train_truck",
                "train_scout",
                "train_sniper",
                "train_technical",
                "train_mob",
                "train_rabble",
            ],
        ),
        ("truck", &["gather"]),
    ] {
        let ids = ids.iter().map(|&id| name(id)).collect();
        additions.type_mut(&TypeName::named(producer)).commands = ids;
    }
    import
        .supply
        .gathers
        .insert(name("gather"), ImportedGather::of_box());
    let upgraded = BTreeSet::from([name("build_fake")]);
    (import.upgraded_actions).insert(TypeName::named("worker"), upgraded);
    let money = DropOffData {
        resources: vec![name("money")],
        dock: None,
    };
    for drop_off in ["center", "factory"] {
        additions.type_mut(&TypeName::named(drop_off)).drop_off = Some(money.clone());
    }
    for (unit, led) in [("mob", true), ("rabble", false)] {
        let spawns = SpawnsData {
            unit_types: vec![name("ranger")],
            count: NonZeroU8::new(10).unwrap(),
            replace_ms: 30_000,
            led,
        };
        additions.type_mut(&TypeName::named(unit)).spawns = Some(spawns);
    }
    // The mortar's one weapon is of its upgrade set alone, which arms it after an upgrade, so
    // its starting set arms it not.
    let mut combat = CombatImport::default();
    for unit in ["ranger", "tank", "technical"] {
        combat.arm(TypeName::named(unit));
    }
    let start = |units: &[&str]| FactionStart {
        name: name("faction"),
        building: name("center"),
        units: units.iter().map(|&unit| name(unit)).collect(),
        angle: Num::ZERO,
        offset: Num::ZERO,
        inner: Num::ZERO,
        outer: Num::ZERO,
        side: None,
        base_side: None,
        locked: false,
    };
    // The scout, unarmed, assaults by its riders, so it fights in the army too
    // (04-capabilities/interaction.md, A transport may assault).
    let assault = EnterData {
        action: name("enter"),
        capacity: 4,
        counts: RiderCount::Size,
        riders: vec![FilterData::all()],
        exit_ms: 0,
        damage: Share::NONE,
        full: Share::NONE,
        capture: false,
        payload: Vec::new(),
        fire: FireData::None,
        fire_when: None,
        sight: false,
        modifier: None,
        open: None,
        assault: Some(Share::billionths(500_000_000).unwrap()),
        heals: false,
        network: false,
        changes: Vec::new(),
        scuttle_ms: None,
        work: Vec::new(),
        exit_paths: Vec::new(),
        lands: false,
    };
    additions.type_mut(&TypeName::named("scout")).enter = Some(assault);
    let sources = BaseSources {
        production: &import,
        combat: &combat,
        additions: &additions,
    };
    let base = FactionBase::of(sources, &start(&["dozer", "worker"]), &[]);
    let names = |names: &[&str]| names.iter().map(|&text| name(text)).collect::<Vec<_>>();
    assert_eq!(
        base,
        FactionBase {
            buildings: names(&["barracks", "factory"]),
            units: names(&[
                "dozer",
                "ranger",
                "mortar",
                "tank",
                "truck",
                "scout",
                "technical",
                "mob",
                "rabble",
            ]),
            army: names(&["ranger", "tank", "scout", "technical", "mob"]),
            gatherers: names(&["dozer", "truck"]),
            drop_offs: names(&["center", "factory"]),
        }
    );
    // A start of no builder has no base buildings, and its faction building's trains alone.
    let alone = FactionBase::of(sources, &start(&[]), &[]);
    assert_eq!(
        (alone.buildings, alone.units),
        (Vec::new(), names(&["dozer"]))
    );
    // The sniper's train needs `science_sniping`: a faction that starts with that perk trains
    // it in its base, after the scout.
    let held = [name("science_sniping")];
    let trained = FactionBase::of(sources, &start(&["dozer", "worker"]), &held);
    assert_eq!(
        trained.units[..7],
        names(&[
            "dozer", "ranger", "mortar", "tank", "truck", "scout", "sniper"
        ])
    );
}

#[test]
fn a_sites_start_is_the_least_share_of_billionths_that_gives_one_life() {
    // 1 of 5,000 is 0.0002 exactly; of 1,200, 0.000833333… up to 833,334 billionths, which
    // gives 1.0000008; of 180, 5,555,555.5… up to 5,555,556; a life of 1 or less starts
    // whole.
    let share = |most: Num| ProductionImport::one_life(most);
    let billionths = |parts| Share::billionths(parts).unwrap();
    assert_eq!(share(Num::int(5000)), billionths(200_000));
    assert_eq!(share(Num::int(1200)), billionths(833_334));
    assert_eq!(share(Num::int(180)), billionths(5_555_556));
    assert_eq!(share(Num::ONE), Share::ALL);
    assert_eq!(share(Num::HALF), Share::ALL);
}

/// A China supply center that trains and frees its truck and stops its gatherers at it, a dock that
/// stays and drives its gatherers through, a pile that goes,
/// a dock of no box, a helipad that frees a helicopter, a tunnel that trains nothing and frees
/// a guard, a Helix whose AI module carries no box, and two hackers.
const SUPPLY: &str = "Object Center\n\
     CommandSet = CenterSet\n\
     Behavior = ProductionUpdate M1\n End\n\
     Behavior = SupplyCenterProductionExitUpdate M2\n  NaturalRallyPoint = X:52 Y:0 Z:0\n End\n\
     Behavior = SpawnBehavior M3\n  SpawnNumber = 1\n  SpawnTemplateName = Truck\n\
       OneShot = Yes\n End\n\
     Behavior = SupplyCenterDockUpdate M4\n  AllowsPassthrough = No\n End\n\
    End\n\
    Object Truck\n Locomotor = SET_NORMAL TankTreads\n\
     Behavior = SupplyTruckAIUpdate M1\n  MaxBoxes = 4\n  SupplyCenterActionDelay = 400\n\
       SupplyWarehouseActionDelay = 1000\n  SupplyWarehouseScanDistance = 700\n End\n\
    End\n\
    Object Dock\n Behavior = SupplyWarehouseDockUpdate M1\n  StartingBoxes = 400\n\
       NumberApproachPositions = 2\n End\nEnd\n\
    Object Pile\n Behavior = SupplyWarehouseDockUpdate M1\n  StartingBoxes = 150\n\
       DeleteWhenEmpty = Yes\n  NumberApproachPositions = -1\n End\nEnd\n\
    Object EmptyDock\n Behavior = SupplyWarehouseDockUpdate M1\n  StartingBoxes = 0\n End\n\
    End\n\
    Object DropZone\n Behavior = OCLUpdate M1\n  OCL = OCL_CargoPlane\n  MinDelay = 240000\n End\n\
    End\n\
    Object Helipad\n CommandSet = HelipadSet\n Behavior = ProductionUpdate M1\n End\n\
     Behavior = SpawnBehavior M2\n  SpawnNumber = 1\n  SpawnTemplateName = Heli\n\
       OneShot = Yes\n End\n\
    End\n\
    Object Heli\n Locomotor = SET_NORMAL JetWings\n\
     Behavior = ChinookAIUpdate M1\n  MaxBoxes = 8\n End\n\
    End\n\
    Object Tunnel\n Behavior = SpawnBehavior M1\n  SpawnNumber = 1\n\
       SpawnTemplateName = Guard\n  OneShot = Yes\n End\n\
    End\n\
    Object Guard\n Locomotor = SET_NORMAL TankTreads\n KindOf = INFANTRY\n\
     Body = ActiveBody M1\n  MaxHealth = 100\n  InitialHealth = 100\n End\nEnd\n\
    Object Haunt\n Behavior = ProductionUpdate M1\n End\n\
     Behavior = SpawnBehavior M2\n  SpawnNumber = 1\n  SpawnTemplateName = Wisp\n End\n\
    End\n\
    Object Wisp\n Locomotor = SET_NORMAL TankTreads\nEnd\n\
    Object Site\n Behavior = ProductionUpdate M1\n End\n\
     Behavior = SpawnBehavior M2\n  SpawnNumber = 3\n  SpawnReplaceDelay = 30000\n\
       SpawnTemplateName = Guard\n  SpawnTemplateName = Watch\n End\n\
    End\n\
    Object Watch\n Locomotor = SET_NORMAL TankTreads\n KindOf = INFANTRY\n\
     Body = ActiveBody M1\n  MaxHealth = 50\n  InitialHealth = 50\n End\nEnd\n\
    Object Shelter\n Behavior = SpawnBehavior M1\n  SpawnNumber = 2\n\
       SpawnTemplateName = Guard\n End\n\
    End\n\
    Object Crypt\n Behavior = ProductionUpdate M1\n End\n\
     Behavior = SpawnBehavior M2\n  SpawnNumber = 2\n  SpawnTemplateName = Ghoul\n End\n\
    End\n\
    Object Ghoul\n Locomotor = SET_NORMAL NoSuchTreads\nEnd\n\
    Object Mob\n Locomotor = SET_NORMAL TankTreads\n\
     Behavior = SpawnBehavior M1\n  SpawnNumber = 3\n  SpawnReplaceDelay = 30000\n\
       SpawnTemplateName = Guard\n  SpawnTemplateName = Watch\n  AggregateHealth = Yes\n End\n\
    End\n\
    Object Jeep\n BuildCost = 500\n BuildTime = 5.0\n\
     BuildVariations = JeepOne JeepTwo\nEnd\n\
    Object JeepOne\n Locomotor = SET_NORMAL TankTreads\nEnd\n\
    ObjectReskin JeepTwo JeepOne\nEnd\n\
    Object Kite\n BuildVariations = JeepOne KiteOne\nEnd\n\
    Object KiteOne\n Locomotor = SET_NORMAL JetWings\nEnd\n\
    Object Burrow\n Behavior = ProductionUpdate M1\n End\n\
     Behavior = SpawnBehavior M2\n  SpawnNumber = 2\n  SpawnTemplateName = Guard\n\
       OneShot = Yes\n End\n\
    End\n\
    Object Crowd\n Behavior = ProductionUpdate M1\n End\n\
     Behavior = SpawnBehavior M2\n  SpawnNumber = 0\n  SpawnTemplateName = Guard\n End\n\
    End\n\
    Object Helix\n Locomotor = SET_NORMAL JetWings\n Behavior = ChinookAIUpdate M1\n End\nEnd\n\
    Object Hacker\n Locomotor = SET_NORMAL TankTreads\n CommandSet = HackerSet\n\
     Behavior = HackInternetAIUpdate M1\n\
      UnpackTime = 7900\n  PackTime = 2100\n  PackUnpackVariationFactor = 0.5\n\
      CashUpdateDelay = 2000\n  CashUpdateDelayFast = 1800\n  RegularCashAmount = 5\n\
      VeteranCashAmount = 6\n  EliteCashAmount = 8\n  HeroicCashAmount = 10\n\
      XpPerCashUpdate = 1\n End\nEnd\n\
    Object Lamer\n Locomotor = SET_NORMAL TankTreads\n Behavior = HackInternetAIUpdate M1\n\
      CashUpdateDelay = 1000\n  CashUpdateDelayFast = 1000\n  PackUnpackVariationFactor = 0.5\n\
     End\nEnd\n";

const SETS: &str = "CommandSet CenterSet\n 1 = Command_Truck\n 2 = Command_Jeep\n\
                      3 = Command_Kite\n 4 = Command_Mob\nEnd\n\
                    CommandSet HelipadSet\n 1 = Command_Heli\nEnd\n\
                    CommandSet HackerSet\n 1 = Command_Internet\nEnd\n";

const BUTTONS: &str = "CommandButton Command_Truck\n Command = UNIT_BUILD\n Object = Truck\nEnd\n\
                       CommandButton Command_Jeep\n Command = UNIT_BUILD\n Object = Jeep\nEnd\n\
                       CommandButton Command_Kite\n Command = UNIT_BUILD\n Object = Kite\nEnd\n\
                       CommandButton Command_Heli\n Command = UNIT_BUILD\n Object = Heli\nEnd\n\
                       CommandButton Command_Mob\n Command = UNIT_BUILD\n Object = Mob\nEnd\n\
                       CommandButton Command_Internet\n Command = HACK_INTERNET\nEnd\n";

#[test]
fn docks_centers_gatherers_and_free_units_take_the_originals_numbers_in_boxes_of_money() {
    // The shipped box of 75; the placed objects, as a map places them.
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[SUPPLY]))
    };
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    rules
        .game_data
        .read(b"GameData\n ValuePerSupplyBox = 75\nEnd\n")
        .unwrap();
    let mut names = ImportNames::default();
    for placed in [
        "Center",
        "Dock",
        "Pile",
        "EmptyDock",
        "DropZone",
        "Helipad",
        "Tunnel",
        "Helix",
        "Site",
        "Burrow",
        "Shelter",
        "Crowd",
        "Haunt",
        "Crypt",
        "Hacker",
        "Lamer",
    ] {
        let object = rules.objects.named(placed).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let declared = declared;
    // The dock's model docks at (10, 20) and the center's at (−5, 0), on the game's axes, each
    // entered at (−20, 20) and left by (30, 20); the dock's and the pile's models each name three
    // waiting places.
    let mut bones = Additions::default();
    for (name, dock) in [("dock", [10.0, 20.0]), ("center", [-5.0, 0.0])] {
        let name = TypeName::new(&ImportName::of(name.as_bytes())).unwrap();
        bones.type_mut(&name).dock = Some(dock);
        bones.type_mut(&name).dock_drive = Some([[-20.0, 20.0], [30.0, 20.0]]);
    }
    for name in ["dock", "pile"] {
        let name = TypeName::new(&ImportName::of(name.as_bytes())).unwrap();
        bones.type_mut(&name).waiting = vec![[1.0, 2.0], [3.0, 4.0], [5.0, 6.0]];
    }
    let produced = Produced::of(&rules, names, bones);
    let (import, additions) = (&produced.import, &produced.stores.additions);
    let supply = &import.supply;
    let name = |name: &str| TypeName::new(&ImportName::of(name.as_bytes())).unwrap();
    let frame = |x: i64, z: i64| FramePoint::new([Num::int(x), Num::int(z)]).unwrap();

    // The dock holds its 400 boxes, 30,000, and stays, docked at (10, −20) on the engine's axes,
    // driven through from (−20, −20) to (30, −20), as it passes its gatherers by default
    // (09-zero-hour.md, The import gives a dock's drive), its waiting places the first 2 of its
    // model's 3, as its 2 approaches name; the pile its 150, 11,250, and goes, docked at its body,
    // of no waiting place, as any number approach it (04-capabilities/production.md, A dock has its
    // point; 04-capabilities/production.md, A node's workers wait at its places).
    let node = |amount, empty, dock, waiting| NodeData {
        resource: declared("money"),
        amount: NonZeroU32::new(amount).unwrap(),
        empty,
        dock,
        waiting,
        cripple: None,
    };
    let waiting = vec![frame(1, -2), frame(3, -4)];
    let driven = GatherDock {
        at: frame(10, -20),
        drive: Some(DockDrive {
            start: frame(-20, -20),
            end: frame(30, -20),
        }),
    };
    let nodes: Vec<(&str, &NodeData)> = additions
        .iter()
        .filter_map(|(name, added)| Some((name.as_str(), added.node.as_ref()?)))
        .collect();
    assert_eq!(
        nodes,
        [
            (
                "dock",
                &node(30_000, EmptyNode::Stays, Some(driven), waiting)
            ),
            ("pile", &node(11_250, EmptyNode::Goes, None, Vec::new())),
        ]
    );
    // The center takes money, docked at (−5, 0) with no drive, as it passes no gatherer, starts
    // its gatherers and frees its truck, which it trains.
    let money = DropOffData {
        resources: vec![declared("money")],
        dock: Some(GatherDock {
            at: frame(-5, 0),
            drive: None,
        }),
    };
    let drop_offs: Vec<(&str, &DropOffData)> = additions
        .iter()
        .filter_map(|(name, added)| Some((name.as_str(), added.drop_off.as_ref()?)))
        .collect();
    assert_eq!(drop_offs, [("center", &money)]);
    let center = produced.added(&name("Center")).production.unwrap();
    assert_eq!(
        (center.gathers, &center.free),
        (true, &vec![declared("truck")])
    );
    // The truck gathers 4 boxes of 75 a trip, a box each 1,000 ms, 30 frames, standing
    // 400 ms, 12 frames, at the center, within 10 m of a dock, and looking 700 m round its
    // dock for another; its gather is the last of its command slots.
    assert_eq!(
        additions.commands(&name("Truck")),
        [declared("gather_truck")]
    );
    let keys = ActionKeys {
        windup_ms: Some(Ranked::One(Number::from(1000))),
        range: Some(Ranked::One(RangeField::Range(ActionRange::meters(
            Num::int(10),
        )))),
        ..ActionKeys::new(Targeting::Unit(vec![FilterData::parse("all").unwrap()]))
    };
    let gather = GatherData {
        resource: declared("money"),
        take: NonZeroU32::new(300).unwrap(),
        unit: NonZeroU32::new(75),
        bounce: Distance::new(Num::int(700)),
        deliver_ms: Some(400),
        bonus: None,
        regroup: [
            "allies:cash_generator",
            "allies:command_center",
            "allies:structure",
        ]
        .map(|text| FilterData::parse(text).unwrap())
        .to_vec(),
    };
    assert_eq!(
        supply.gathers[&declared("gather_truck")].table(),
        keys.table(&gather)
    );
    assert_eq!(supply.gathers.len(), 1);
    // The hacker hacks as its last command: a windup of its unpack, 7,900 ms, 237 frames, spread
    // by half each way, then a channel of no end that pays its regular 5 of money each 2,000 ms,
    // 60 frames, and makes an order wait its pack, 2,100 ms, 63 frames. The lamer, of no unpack,
    // no pack and no cash, pays 1, as the original falls through its levels to it, and spreads
    // nothing, as its windup is none. Its hack button makes the hack, which it holds once.
    assert_eq!(
        additions.commands(&name("Hacker")),
        [declared("hack_hacker")]
    );
    assert_eq!(
        import.panel.made_of(&name("Hacker"), "Command_Internet"),
        Some(declared("hack_hacker"))
    );
    let hack = |windup_ms: Option<i64>, tick_ms: i64, wind_down_ms: Option<i64>, cash| {
        let ms = |ms: Option<i64>| ms.map(|ms| Ranked::One(Number::from(ms)));
        ActionKeys {
            windup_ms: ms(windup_ms),
            channel: Some(ChannelData {
                duration_ms: None,
                tick_ms: Ranked::One(Number::from(tick_ms)),
                damage_interrupts: false,
                windup_spread: Some(Ranked::One(Number::Value(Scalar::Decimal(Num::HALF)))),
                wind_down_ms: ms(wind_down_ms),
                pays: Some(ChannelPaysData {
                    resource: declared("money"),
                    track: None,
                    amount: vec![cash],
                }),
            }),
            ..ActionKeys::new(Targeting::None)
        }
    };
    let hacks: Vec<(&str, &ActionKeys)> = supply
        .hacks
        .iter()
        .map(|(name, keys)| (name.as_str(), keys))
        .collect();
    assert_eq!(
        hacks,
        [
            ("hack_hacker", &hack(Some(7900), 2000, Some(2100), 5)),
            ("hack_lamer", &hack(None, 1000, None, 1)),
        ]
    );
    // The jeep, of no locomotor, trains as its own type, which walks as its variations do; the
    // kite, one of whose variations flies, trains as its first variation alone
    // (04-capabilities/00-overview.md, A unit type may vary its units).
    for (train, unit) in [("train_jeep", "jeep"), ("train_kite", "kite")] {
        let MadeSection::Train(made) = &import.actions[&declared(train)].made else {
            panic!("{train}");
        };
        assert_eq!(made.unit_type, declared(unit));
    }
    let unalike = Dropped::of("Kite", VariationDropCause::Unalike);
    let dropped: Vec<_> = rules.variations.dropped().iter().collect();
    assert_eq!(dropped, [&unalike]);
    // The site of a production update keeps 3 spawns of a guard and a watch in turn, each back
    // 30,000 ms, 900 frames, after it dies, and trains nothing, its production section of no
    // spawn (09-zero-hour.md, A kept `SpawnBehavior` converts to spawns;
    // 04-capabilities/production.md, Spawns take their types in turn).
    let spawns = SpawnsData {
        unit_types: vec![declared("guard"), declared("watch")],
        count: NonZeroU8::new(3).unwrap(),
        replace_ms: 30_000,
        led: false,
    };
    let site = produced.added(&name("Site"));
    assert_eq!(site.spawns, Some(spawns.clone()));
    assert_eq!(site.production.unwrap().free, Vec::<DeclaredName>::new());
    // The mob, which the center trains, walks and leads its 3 spawns of a guard and a watch in
    // turn, of no production section, as they bud from each other, and its train converts, as
    // it walks by them (09-zero-hour.md, The import converts a mob).
    let led = SpawnsData {
        led: true,
        ..spawns
    };
    let mob = produced.added(&name("Mob"));
    assert_eq!((mob.spawns, mob.production), (Some(led), None));
    let MadeSection::Train(made) = &import.actions[&declared("train_mob")].made else {
        panic!("train_mob");
    };
    assert_eq!(made.unit_type, declared("mob"));
    // The burrow, which trains nothing, frees its two guards by the production of its update,
    // and keeps none.
    let burrow = produced.added(&name("Burrow"));
    let free = burrow.production.unwrap().free;
    assert_eq!(free, [declared("guard"), declared("guard")]);
    assert_eq!(burrow.spawns, None);
    // The shelter, of no production, keeps its 2 guards all the same, with no section, as they
    // leave at the open ground nearest it (04-capabilities/production.md, A kept spawn needs no
    // production section).
    let shelter = produced.added(&name("Shelter"));
    let guards = SpawnsData {
        unit_types: vec![declared("guard")],
        count: NonZeroU8::new(2).unwrap(),
        replace_ms: 0,
        led: false,
    };
    assert_eq!((shelter.spawns, shelter.production), (Some(guards), None));
    // The drop zone, whose list is made where it stands, the dock of no box, the helicopter, which
    // flies, the one-shot guard of a tunnel, of no production, so of no section to free it, the
    // guard a crowd keeps none of, the ghoul a crypt keeps, whose locomotor no file defines, so
    // it gives no type, and the wisp a haunt keeps, of no life, are dropped, in the order the
    // types are visited; the Helix, of no box, is no gatherer, so nothing of it is
    // dropped. Of the hacker go its cash past regular, its experience, its delay in a building
    // and its pack's spread; the lamer, whose cash is 1 at each level, whose delays are one and
    // who packs at once, loses nothing. The mob, which the walk visits last as the center trains
    // it, loses its spawns' own catch-up.
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Supply(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Guard", SupplyDropCause::BadNumber),
            ("Ghoul", SupplyDropCause::NoType),
            ("DropZone", SupplyDropCause::ObjectsOverTime),
            ("EmptyDock", SupplyDropCause::NoBoxes),
            ("Hacker", SupplyDropCause::HackVeterancy),
            ("Hacker", SupplyDropCause::HackExperience),
            ("Hacker", SupplyDropCause::HackInBuilding),
            ("Hacker", SupplyDropCause::PackSpread),
            ("Wisp", SupplyDropCause::Unliving),
            ("Heli", SupplyDropCause::NoWalker),
            ("Guard", SupplyDropCause::NoExit),
            ("Mob", SupplyDropCause::LedSpawns),
        ]
    );
}

/// A converted button's type of build variations and the objects its prerequisites name join the
/// walk, so their own command sets convert too: the center trains the jeep and the rover, whose
/// one variation, the scout, fields each, and whose set trains the wisp, a command of both; the
/// wisp needs the lab, which no button makes and no map places, and whose set trains the ghost.
/// The lab's upgraded set's buttons convert as its own set's do, once each: it trains the imp,
/// which joins the walk, beside the ghost (09-zero-hour.md, An upgrade's set builds what it
/// shows).
#[test]
fn a_variation_a_prerequisite_and_an_upgraded_set_convert_their_command_sets_and_a_sale_its_refund()
{
    const OBJECTS: &str = "\
        Object Center\n BuildCost = 1001\n CommandSet = CenterSet\n\
         Behavior = ProductionUpdate M1\n End\nEnd\n\
        Object Jeep\n BuildCost = 500\n BuildTime = 5.0\n BuildVariations = Scout\nEnd\n\
        Object Rover\n BuildCost = 600\n BuildTime = 5.0\n BuildVariations = Scout\nEnd\n\
        Object Scout\n Locomotor = SET_NORMAL TankTreads\n CommandSet = ScoutSet\n\
         Behavior = ProductionUpdate M1\n End\nEnd\n\
        Object Wisp\n Locomotor = SET_NORMAL TankTreads\n BuildCost = 100\n BuildTime = 1.0\n\
         Prerequisites\n  Object = Lab\n End\nEnd\n\
        Object Lab\n BuildCost = 1001\n RefundValue = 300\n CommandSet = LabSet\n\
         Behavior = ProductionUpdate M1\n End\n\
         Behavior = CommandSetUpgrade M2\n  TriggeredBy = Upgrade_Lab\n  CommandSet = LabUpSet\n\
         End\nEnd\n\
        Object Ghost\n Locomotor = SET_NORMAL TankTreads\n BuildCost = 100\n BuildTime = 1.0\n\
        End\n\
        Object Imp\n Locomotor = SET_NORMAL TankTreads\n BuildCost = 100\n BuildTime = 1.0\n\
        End\n";
    const SETS: &str = "CommandSet CenterSet\n 1 = Command_Jeep\n 2 = Command_Rover\n\
                         14 = Command_Sell\nEnd\n\
                        CommandSet ScoutSet\n 1 = Command_Wisp\nEnd\n\
                        CommandSet LabSet\n 1 = Command_Ghost\n 14 = Command_Sell\nEnd\n\
                        CommandSet LabUpSet\n 1 = Command_Ghost\n 2 = Command_Imp\n\
                         3 = Command_Imp\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Jeep\n Command = UNIT_BUILD\n Object = Jeep\nEnd\n\
        CommandButton Command_Rover\n Command = UNIT_BUILD\n Object = Rover\nEnd\n\
        CommandButton Command_Wisp\n Command = UNIT_BUILD\n Object = Wisp\nEnd\n\
        CommandButton Command_Ghost\n Command = UNIT_BUILD\n Object = Ghost\nEnd\n\
        CommandButton Command_Imp\n Command = UNIT_BUILD\n Object = Imp\nEnd\n\
        CommandButton Command_Sell\n Command = SELL\nEnd\n";
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]))
    };
    rules.game_data.sell_share = 0.5;
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    let center = rules.objects.named("Center").unwrap();
    names.unit_type(center, &rules).unwrap();
    let produced = Produced::of(&rules, names, Additions::default());
    let import = &produced.import;
    let declared = declared;
    for train in [
        "train_jeep",
        "train_rover",
        "train_wisp",
        "train_ghost",
        "train_imp",
    ] {
        assert!(
            import.actions.contains_key(&declared(train)),
            "{train}: {:?}, {:?}",
            import.actions.keys().collect::<Vec<_>>(),
            produced.stores.losses
        );
    }
    let wisp = [declared("train_wisp")];
    for parent in ["jeep", "rover"] {
        let commands = produced.stores.additions.commands(&TypeName::named(parent));
        assert_eq!(commands, wisp, "{parent}");
    }
    let lab = TypeName::named("lab");
    assert_eq!(
        produced.stores.additions.commands(&lab),
        [declared("train_ghost"), declared("train_imp")]
    );
    let at = |place: u8, action: &str| PanelPlace {
        place: NonZeroU8::new(place).unwrap(),
        button: PanelButton::Action(declared(action)),
    };
    let upgraded = [at(1, "train_ghost"), at(2, "train_imp"), at(3, "train_imp")];
    let upgraded = PanelPlaces::try_from(upgraded.to_vec()).unwrap();
    let tag = declared("upgrade_lab_commandset");
    assert_eq!(
        import.panel.upgraded[&lab],
        [PanelUpgrade::new(tag, upgraded).unwrap()]
    );
    // The center's sale gives back half of its 1001, 500.5 rounded down to 500; the lab's its
    // refund of 300, whatever its cost; each over 6 seconds. The scout's set holds no sale.
    let sale = |refund: u32| SellData {
        refund: BTreeMap::from([(rules.names.money.clone(), refund)]),
        time_ms: 6_000,
    };
    let sells: Vec<(&str, &SellData)> = produced
        .stores
        .additions
        .iter()
        .filter_map(|(name, added)| Some((name.as_str(), added.sell.as_ref()?)))
        .collect();
    assert_eq!(sells, [("center", &sale(500)), ("lab", &sale(300))]);
}

/// A button the import drops leaves nothing of its plan: the type it makes and those it requires
/// are no unit types, so no producers, its action has no text, and its sciences no perk; and a
/// set that holds a button twice has its action once.
#[test]
fn a_dropped_button_leaves_no_type_text_or_science_and_a_button_twice_gives_its_action_once() {
    const SETS: &str = "CommandSet CenterSet\n 1 = Command_Long\n 2 = Command_Jeep\n\
                         3 = Command_Jeep\n 4 = Command_Slow\nEnd\n\
                        CommandSet LabSet\n 1 = Command_Ghost\nEnd\n";
    let name = declared;
    // A name of 60 bytes is a unit type's, and `train_` before it passes the 64 a name holds.
    let long = format!("T{}", "x".repeat(59));
    assert_eq!(long.len() + "train_".len(), DeclaredName::MAX_LEN + 2);
    let objects = format!(
        "Object Center\n CommandSet = CenterSet\n Behavior = ProductionUpdate M1\n End\nEnd\n\
         Object {long}\n Locomotor = SET_NORMAL TankTreads\n BuildTime = 1.0\n\
          Prerequisites\n  Object = Lab\n  Science = SCIENCE_Long\n End\nEnd\n\
         Object Lab\n CommandSet = LabSet\n Behavior = ProductionUpdate M1\n End\nEnd\n\
         Object Jeep\n Locomotor = SET_NORMAL TankTreads\n BuildTime = 1.0\n\
          Prerequisites\n  Science = SCIENCE_Jeep\n End\nEnd\n\
         Object Ghost\n Locomotor = SET_NORMAL TankTreads\n BuildTime = 1.0\nEnd\n"
    );
    let buttons = format!(
        "CommandButton Command_Long\n Command = UNIT_BUILD\n Object = {long}\nEnd\n\
         CommandButton Command_Jeep\n Command = UNIT_BUILD\n Object = Jeep\nEnd\n\
         CommandButton Command_Ghost\n Command = UNIT_BUILD\n Object = Ghost\nEnd\n\
         CommandButton Command_Slow\n Command = PLAYER_UPGRADE\n Upgrade = Upgrade_Slow\n\
          Science = SCIENCE_Slow\nEnd\n"
    );
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[&objects]))
    };
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(buttons.as_bytes()).unwrap();
    // An upgrade of a build time below 0 drops its research, after its sciences read.
    let upgrades = "Upgrade Upgrade_Slow\n BuildTime = -1.0\nEnd\n";
    rules.upgrades.read(upgrades.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    let center = rules.objects.named("Center").unwrap();
    names.unit_type(center, &rules).unwrap();
    let mut names = names.into_production();
    let mut stores = Stores::default();
    let cx = ProductionCx {
        rules: &rules,
        names: &mut names,
        stores: &mut stores,
    };
    let import = ProductionImport::of(cx, &BTreeSet::new()).unwrap();
    let dropped = stores.losses.dropped(|loss| match loss {
        ImportLoss::Button(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Command_Long", ButtonDropCause::LongName),
            ("Command_Slow", ButtonDropCause::BadTime)
        ]
    );
    // Neither the long object nor the lab it requires is a type, so the lab's set, which makes
    // the ghost, is never read.
    let types: Vec<String> = names
        .typed_objects()
        .into_iter()
        .map(|named| named.name.to_string())
        .collect();
    assert_eq!(types, ["center", "jeep"]);
    let actions: Vec<&str> = import.actions.keys().map(DeclaredName::as_str).collect();
    assert_eq!(actions, ["train_jeep"]);
    let texts: Vec<&str> = import.texts.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(texts, ["action-train-jeep"]);
    assert_eq!(import.sciences, BTreeSet::from(["SCIENCE_Jeep".to_owned()]));
    let center = TypeName::named("center");
    assert_eq!(stores.additions.commands(&center), [name("train_jeep")]);

    // The jeep's button gives its action the first time its producer's set holds it, and none
    // the second.
    let mut names = ImportNames::default().into_production();
    let mut stores = Stores::default();
    let mut cx = ProductionCx {
        rules: &rules,
        names: &mut names,
        stores: &mut stores,
    };
    let producer = NamedObject {
        name: center,
        object: rules.objects.named("Center").unwrap(),
    };
    let mut import = ProductionImport::default();
    let mut made = || {
        let made = import.button(&mut cx, &producer, "Command_Jeep").unwrap();
        (made.action, made.unit.map(|unit| unit.name.to_string()))
    };
    let jeep = Some("jeep".to_owned());
    assert_eq!(made(), (Some(name("train_jeep")), jeep.clone()));
    assert_eq!(made(), (None, jeep));
}

/// A button a map's script adds to a type's panel is an action of each type of its set, barred from
/// every player and at its place, or, where the set holds a button there, at its first free place;
/// one the set holds already adds nothing. What a script's button orders is each such type's, a
/// train a bot's too, a build and a command no bot's, and the button at its place replaced; a
/// button that made nothing and a type of no set order nothing.
#[test]
fn a_scripts_button_is_barred_on_each_type_of_its_set_and_orders_what_it_made() {
    const SETS: &str = "CommandSet CenterSet\n 1 = Command_Jeep\n 3 = Command_Sell\nEnd\n\
                        CommandSet DozerSet\n 2 = Command_Hut\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Jeep\n Command = UNIT_BUILD\n Object = Jeep\nEnd\n\
        CommandButton Command_Tank\n Command = UNIT_BUILD\n Object = Tank\nEnd\n\
        CommandButton Command_Truck\n Command = UNIT_BUILD\n Object = Truck\nEnd\n\
        CommandButton Command_Sell\n Command = SELL\nEnd\n\
        CommandButton Command_Hut\n Command = DOZER_CONSTRUCT\n Object = Hut\nEnd\n";
    const OBJECTS: &str = "\
        Object Center\n CommandSet = CenterSet\n Behavior = ProductionUpdate M1\n End\nEnd\n\
        Object Hut\n KindOf = STRUCTURE\n CommandSet = CenterSet\n\
         Behavior = ProductionUpdate M1\n End\n Geometry = BOX\n GeometryMajorRadius = 10.0\n GeometryMinorRadius = 10.0\n\
         GeometryHeight = 10.0\n BuildTime = 1.0\nEnd\n\
        Object Dozer\n CommandSet = DozerSet\n Locomotor = SET_NORMAL TankTreads\nEnd\n\
        Object Jeep\n Locomotor = SET_NORMAL TankTreads\n BuildTime = 1.0\nEnd\n\
        Object Tank\n Locomotor = SET_NORMAL TankTreads\n BuildTime = 1.0\nEnd\n\
        Object Truck\n Locomotor = SET_NORMAL TankTreads\n BuildTime = 1.0\nEnd\n";
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]))
    };
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for object in ["Center", "Dozer"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let mut names = names.into_production();
    let mut stores = Stores::default();
    let cx = ProductionCx {
        rules: &rules,
        names: &mut names,
        stores: &mut stores,
    };
    let button = |object: &str, button: &str, place| ScriptButton {
        object: object.to_owned(),
        button: button.to_owned(),
        place,
    };
    let added = BTreeSet::from([
        button("Center", "Command_Jeep", Some(5)),
        button("Center", "Command_Tank", Some(3)),
        button("Center", "Command_Truck", Some(9)),
    ]);
    let import = ProductionImport::of(cx, &added).unwrap();
    let action = |name| PanelButton::Action(declared(name));
    for building in ["center", "hut"].map(TypeName::named) {
        let added = stores.additions.get(&building).unwrap();
        let [jeep, tank, truck] = ["train_jeep", "train_tank", "train_truck"].map(declared);
        assert_eq!(added.commands, [jeep, tank.clone(), truck.clone()]);
        assert_eq!(added.barred, [tank, truck]);
        let places: Vec<(u8, PanelButton)> = (import.panel.places[&building].iter())
            .map(|placed| (placed.place.get(), placed.button.clone()))
            .collect();
        assert_eq!(
            places,
            [
                (1, action("train_jeep")),
                (3, PanelButton::Command(PanelCommand::Sell)),
                (2, action("train_tank")),
                (9, action("train_truck")),
            ]
        );
    }
    let dozer = stores.additions.get(&TypeName::named("dozer")).unwrap();
    assert!(dozer.barred.is_empty());
    let orders = |of: &ScriptButton| import.script_button(&rules, of);
    let each = |gives: ButtonGives, bots| -> Vec<NamedOrder> {
        let types = ["center", "hut"].map(declared);
        (types.into_iter())
            .map(|unit_type| NamedOrder {
                unit_type,
                gives: gives.clone(),
                bots,
            })
            .collect()
    };
    let acts = |name: &str| ButtonGives::Action {
        action: declared(name),
    };
    let sell = ButtonGives::Command {
        command: UnitCommand::Sell,
    };
    assert_eq!(
        orders(&button("Hut", "Command_Tank", Some(3))),
        ButtonOrders {
            orders: each(acts("train_tank"), true),
            replaced: each(sell.clone(), false),
        }
    );
    assert_eq!(
        orders(&button("Center", "Command_Sell", None)),
        ButtonOrders {
            orders: each(sell, false),
            replaced: Vec::new(),
        }
    );
    let jeep = orders(&button("Center", "Command_Jeep", Some(1)));
    assert_eq!(jeep.replaced, []);
    assert_eq!(
        orders(&button("Dozer", "Command_Hut", None)).orders,
        [NamedOrder {
            unit_type: declared("dozer"),
            gives: acts("build_hut"),
            bots: false,
        }]
    );
    for nothing in [
        button("Dozer", "Command_Jeep", None),
        button("Jeep", "Command_Jeep", None),
        button("Gone", "Command_Jeep", None),
    ] {
        assert_eq!(orders(&nothing), ButtonOrders::default());
    }
    // A script's press of a train is each such type's, at none; a sale, a build, and a button no
    // set holds, though a script adds it, are none's.
    let press = |name: &str| import.script_press(&rules, &ScriptPress::Button(name.to_owned()));
    let trains = ["center", "hut"].map(|unit_type| PressedOrder {
        unit_type: declared(unit_type),
        gives: acts("train_jeep"),
        takes: PressTakes::None,
        power: None,
    });
    assert_eq!(press("Command_Jeep").orders, trains);
    for nothing in ["Command_Sell", "Command_Hut", "Command_Tank", "Gone"] {
        assert_eq!(press(nothing), PressedOrders::default(), "{nothing}");
    }
}

/// A type a button makes whose name another object took stops the import, as a second object of
/// a name does wherever a type is made.
#[test]
fn a_button_of_a_type_whose_name_another_object_took_stops_the_import() {
    const OBJECTS: &str = "\
        Object Center\n CommandSet = CenterSet\n Behavior = ProductionUpdate M1\n End\nEnd\n\
        Object Jeep\n Locomotor = SET_NORMAL TankTreads\n BuildTime = 1.0\nEnd\n\
        Object JEEP\nEnd\n";
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]))
    };
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    let sets = "CommandSet CenterSet\n 1 = Command_Jeep\nEnd\n";
    rules.sets.read(sets.as_bytes()).unwrap();
    let buttons = "CommandButton Command_Jeep\n Command = UNIT_BUILD\n Object = Jeep\nEnd\n";
    rules.buttons.read(buttons.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    names.take(rules.objects.named("JEEP").unwrap()).unwrap();
    let center = rules.objects.named("Center").unwrap();
    names.unit_type(center, &rules).unwrap();
    let mut names = names.into_production();
    let cx = ProductionCx {
        rules: &rules,
        names: &mut names,
        stores: &mut Stores::default(),
    };
    let clash = ProductionImport::of(cx, &BTreeSet::new()).unwrap_err();
    let taken = NameClash {
        space: NameSpace::UnitType,
        first: "JEEP".to_owned(),
        second: "Jeep".to_owned(),
    };
    assert!(
        matches!(&clash, ZeroHourError::Name(NameError::Clash(refused)) if *refused == taken),
        "{clash:?}"
    );
}

#[test]
fn an_airfield_of_no_exit_module_makes_its_trains_at_its_helipad_and_its_jets_at_its_places() {
    // A queue and a parking, of no exit module: its helipad at (5, 10) on the game's axes is its
    // exit, (5, −10) on the engine's, with no rally of its own; its places, at (20, 30) facing 90°
    // and (20, −30) facing −90°, are at (20, −30) and (20, 30) on the engine's axes, facing alike,
    // the first's jet made in its hangar at (10, 30), (10, −30) on the engine's, and its
    // airfield's prep points and runway turn the same way; a producer of no parking has
    // neither (09-zero-hour.md, A helipad is an exit; 09-zero-hour.md, The import flies a winged
    // locomotor).
    let airfield = IniBuild {
        queue: Some(1),
        parking: Some(IniParking::default()),
        ..IniBuild::default()
    };
    let place = |y: f32, angle: f32, hangar| PlaceBones {
        at: [20.0, y],
        angle,
        hangar,
        prep: [25.0, y],
        runway: 0,
    };
    let bones = AirfieldBones {
        places: vec![
            place(30.0, 90.0, Some([10.0, 30.0])),
            place(-30.0, -90.0, None),
        ],
        runways: vec![[[40.0, 0.0], [140.0, 0.0]]],
    };
    let points = ExitPoints {
        helipad: Some([5.0, 10.0]),
        airfield: Some(bones.clone()),
    };
    let section = points.clone().section(&airfield).unwrap();
    let frame = |x: i64, z: i64| FramePoint::new([Num::int(x), Num::int(z)]).unwrap();
    assert_eq!(section.exit, Some(frame(5, -10)));
    assert_eq!(section.rally, None);
    assert_eq!(
        section.places,
        [
            PlaceData {
                at: frame(20, -30),
                angle: Num::int(90),
                exit: Some(frame(10, -30)),
            },
            PlaceData {
                at: frame(20, 30),
                angle: Num::int(-90),
                exit: None,
            },
        ]
    );
    let name = TypeName::named("airfield");
    // It heals its module's 10 life a second, so it docks the allied aircraft above the ground,
    // and its approach lies 50 m up, past each runway's end by three quarters of its length.
    let parking = IniParking {
        heal: 10.0,
        approach_height: 50.0,
        ..IniParking::default()
    };
    let mut additions = Additions::default();
    additions.type_mut(&name).production = Some(section);
    additions.type_mut(&name).airfield_bones = Some(bones);
    let import = ProductionImport {
        parkings: BTreeMap::from([(name.clone(), parking)]),
        ..ProductionImport::default()
    };
    let prep = |z: i64| AirfieldPlace {
        prep: frame(25, z),
        runway: 0,
    };
    let names = RulesNames::default();
    import.airfields(&names, &mut additions);
    assert_eq!(
        additions.get(&name).unwrap().airfield.clone().unwrap(),
        AirfieldData {
            places: vec![prep(-30), prep(30)],
            runways: vec![RunwayData {
                start: frame(40, 0),
                end: frame(140, 0),
            }],
            approach: ApproachData {
                height: Num::int(50),
                past: Num::from_bits(3 << (Num::FRAC_BITS - 2)),
            },
            heal: Some(Num::int(10)),
            docks: Some(FilterData::parse("allies:vehicle:aircraft:air_target").unwrap()),
        }
    );
    let plain = IniBuild {
        parking: None,
        ..airfield
    };
    let section = points.section(&plain).unwrap();
    assert_eq!((section.exit, section.places), (None, Vec::new()));
}

#[test]
fn an_overcharge_is_a_toggle_of_its_plant_that_drains_its_life_and_holds_its_bonus() {
    // A plant of an `EnergyBonus` of 5 that drains 3 % of its most life a second with no floor,
    // and a reactor of 9 that drains 6 % and turns off below 50 %; a shed of no module, and a
    // leak that drains -3 %, drop the button.
    const OBJECTS: &str = "\
        Object Plant\n CommandSet = PlantSet\n EnergyProduction = 10\n EnergyBonus = 5\n\
         Behavior = OverchargeBehavior M1\n  HealthPercentToDrainPerSecond = 3%\n\
          NotAllowedWhenHealthBelowPercent = 0%\n End\nEnd\n\
        Object Reactor\n CommandSet = PlantSet\n EnergyProduction = 18\n EnergyBonus = 9\n\
         Behavior = OverchargeBehavior M1\n  HealthPercentToDrainPerSecond = 6%\n\
          NotAllowedWhenHealthBelowPercent = 50%\n End\nEnd\n\
        Object Shed\n CommandSet = PlantSet\n EnergyProduction = 1\nEnd\n\
        Object Leak\n CommandSet = PlantSet\n EnergyBonus = 5\n\
         Behavior = OverchargeBehavior M1\n  HealthPercentToDrainPerSecond = -3%\n End\nEnd\n";
    const SETS: &str = "CommandSet PlantSet\n 1 = Command_Overcharge\nEnd\n";
    const BUTTONS: &str = "CommandButton Command_Overcharge\n Command = TOGGLE_OVERCHARGE\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for object in ["Plant", "Reactor", "Shed", "Leak"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let produced = Produced::of(&rules, names, Additions::default());
    let import = &produced.import;
    // The game's shares as `INI::parsePercentToReal` reads them, 3 / 100 and 6 / 100 in
    // single precision, each to its nearest step of 2⁻²⁴.
    let share = |percent: f32| game_float::to_num(percent / 100.0).unwrap();
    let toggle = |drain: f32, floor: Option<f32>, bonus: &str| OverchargeToggle {
        drain: share(drain),
        floor: floor.map(share),
        bonus: declared(bonus),
    };
    let names = &rules.names;
    for (plant, made) in [
        ("plant", toggle(3.0, None, "overcharge_5")),
        ("reactor", toggle(6.0, Some(50.0), "overcharge_9")),
    ] {
        let id = declared(&format!("overcharge_{plant}"));
        let commands = produced.stores.additions.commands(&TypeName::named(plant));
        assert_eq!(commands, std::slice::from_ref(&id), "{plant}");
        let message = text_id(&format!("action-overcharge-{plant}"));
        let expected = ImportedAction {
            keys: made.keys(&names.life, &message),
            made: MadeSection::Toggle,
        };
        assert_eq!(import.actions[&id], expected, "{plant}");
    }
    // Its table: no target, a share of the life pool each second, the floor where it has one,
    // and the bonus it holds while on.
    let table = |plant: &str| Toml::write(&import.actions[&declared(plant)].table());
    let plant = table("overcharge_plant");
    for line in [
        "targeting = \"none\"",
        "hold = \"overcharge_5\"",
        &format!("[toggle.cost_per_second.life]\nshare = \"{}\"", share(3.0)),
    ] {
        assert!(plant.contains(line), "{line} of {plant}");
    }
    assert!(!plant.contains("off_below"), "{plant}");
    let reactor = table("overcharge_reactor");
    assert!(reactor.contains("off_below = \"0.5\""), "{reactor}");
    // A modifier for each bonus, which adds it to power.
    let bonus =
        |amount: i64| ImportedModifier::adding([(names.power.clone(), Number::from(amount))]);
    assert_eq!(produced.stores.modifiers.of("overcharge_5"), &bonus(5));
    assert_eq!(produced.stores.modifiers.of("overcharge_9"), &bonus(9));
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Button(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Command_Overcharge", ButtonDropCause::BadNumber),
            ("Command_Overcharge", ButtonDropCause::NoObject),
        ]
    );
}

#[test]
fn a_switch_is_a_cast_of_its_unit_that_locks_its_slot_and_tests_the_upgrade_it_needs() {
    // A ranger made locked to its `PRIMARY`, whose set switches to its `PRIMARY` and, by an
    // upgrade it needs, to its `SECONDARY`; a cannon made locked to its `SECONDARY`, of the
    // second button alone, to which it starts switched; a trap,
    // whose switch names no slot, drops its button. A demo trap starts on its proximity mode's
    // `SECONDARY`, and its switch to its detonation's `PRIMARY` kills it.
    const OBJECTS: &str = "\
        Object Ranger\n CommandSet = RangerSet\n\
         Behavior = LockWeaponCreate M1\n  SlotToLock = PRIMARY\n End\nEnd\n\
        Object Cannon\n CommandSet = CannonSet\n\
         Behavior = LockWeaponCreate M1\n  SlotToLock = SECONDARY\n End\nEnd\n\
        Object Trap\n CommandSet = TrapSet\nEnd\n\
        Object Bomb\n CommandSet = BombSet\n\
         Behavior = DemoTrapUpdate M1\n  DefaultProximityMode = Yes\n\
          DetonationWeaponSlot = PRIMARY\n  ProximityModeWeaponSlot = SECONDARY\n\
          ManualModeWeaponSlot = TERTIARY\n End\nEnd\n";
    const SETS: &str = "\
        CommandSet RangerSet\n 2 = Command_Gun\n 4 = Command_Flash\nEnd\n\
        CommandSet CannonSet\n 3 = Command_Flash\nEnd\n\
        CommandSet TrapSet\n 1 = Command_Trap\nEnd\n\
        CommandSet BombSet\n 1 = Command_Gun\n 2 = Command_Manual\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Gun\n Command = SWITCH_WEAPON\n WeaponSlot = PRIMARY\nEnd\n\
        CommandButton Command_Flash\n Command = SWITCH_WEAPON\n WeaponSlot = SECONDARY\n\
         Options = CHECK_LIKE NEED_UPGRADE\n Upgrade = Upgrade_Flash\nEnd\n\
        CommandButton Command_Trap\n Command = SWITCH_WEAPON\nEnd\n\
        CommandButton Command_Manual\n Command = SWITCH_WEAPON\n WeaponSlot = TERTIARY\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for object in ["Ranger", "Cannon", "Trap", "Bomb"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let produced = Produced::of(&rules, names, Additions::default());
    let import = &produced.import;
    let switch = |object: &str| WeaponSwitch::of(rules.objects.named(object).unwrap(), &rules);
    let (ranger, cannon) = (switch("Ranger").unwrap(), switch("Cannon").unwrap());
    // The switch to `SECONDARY` holds while its unit holds the upgrade's tag.
    let held = Some(TagFilterData::new([FilterTag {
        name: declared("upgrade_flash_held"),
        negated: false,
    }]));
    let names = &rules.names;
    let ranger_made = vec![
        ("switch_primary_ranger", None, (ranger, WeaponSlot::Primary)),
        (
            "switch_secondary_ranger",
            held.clone(),
            (ranger, WeaponSlot::Secondary),
        ),
    ];
    let cannon_made = vec![(
        "switch_secondary_cannon",
        held,
        (cannon, WeaponSlot::Secondary),
    )];
    for (unit, made) in [("ranger", ranger_made), ("cannon", cannon_made)] {
        let commands = produced.stores.additions.commands(&TypeName::named(unit));
        let ids: Vec<DeclaredName> = made.iter().map(|(id, ..)| declared(id)).collect();
        assert_eq!(commands, ids, "{unit}");
        for (id, when, (switch, slot)) in made {
            let message = action_message(&declared(id));
            let expected = ImportedAction {
                keys: SwitchCast::keys(when, &message),
                made: MadeSection::Switch(SwitchCast::of(switch, slot, names)),
            };
            assert_eq!(import.actions[&declared(id)], expected, "{id}");
        }
    }
    // The switch back to the start purges each other slot's lock; another purges the rest and
    // applies its own, of no end, each on its unit.
    let table = |id: &str| Toml::write(&import.actions[&declared(id)].table());
    let back = table("switch_primary_ranger");
    assert!(back.contains("targeting = \"none\""), "{back}");
    let purge = |tag: &str| {
        format!("[[on_resolve]]\nto = \"source\"\n\n[on_resolve.purge]\ntag = \"{tag}\"")
    };
    let lock = |id: &str| {
        format!("[[on_resolve]]\nto = \"source\"\n\n[on_resolve.modifier]\nid = \"{id}\"")
    };
    for line in [
        purge("weapon_lock_secondary"),
        purge("weapon_lock_tertiary"),
    ] {
        assert!(back.contains(&line), "{line} of {back}");
    }
    assert!(!back.contains("modifier"), "{back}");
    let flash = table("switch_secondary_ranger");
    for line in [purge("weapon_lock_tertiary"), lock("weapon_lock_secondary")] {
        assert!(flash.contains(&line), "{line} of {flash}");
    }
    assert!(
        !flash.contains("tag = \"weapon_lock_secondary\""),
        "{flash}"
    );
    // The cannon's start is its `SECONDARY`, so its switch to it only purges the others' locks.
    let cannon = table("switch_secondary_cannon");
    for line in [purge("weapon_lock_primary"), purge("weapon_lock_tertiary")] {
        assert!(cannon.contains(&line), "{line} of {cannon}");
    }
    assert!(!cannon.contains("modifier"), "{cannon}");
    // The demo trap's switch to its manual mode purges its detonation's lock and applies its own;
    // its detonation kills it, by 999,999 of `unresistable`, past any armor's share.
    let bomb = switch("Bomb").unwrap();
    assert_eq!(bomb.start(), WeaponSlot::Secondary);
    assert_eq!(bomb.detonates(), Some(WeaponSlot::Primary));
    let manual = table("switch_tertiary_bomb");
    for line in [purge("weapon_lock_primary"), lock("weapon_lock_tertiary")] {
        assert!(manual.contains(&line), "{line} of {manual}");
    }
    assert_eq!(
        table("switch_primary_bomb"),
        "name = \"action-switch-primary-bomb\"\ntargeting = \"none\"\n\n[[on_resolve]]\n\
         to = \"source\"\n\n[on_resolve.damage]\namount = 999999\nkind = \"unresistable\"\n"
    );
    // Each type of a switch that needs an upgrade holds its tag by an entry of it.
    let entry = UpgradeData {
        triggers: vec![declared("upgrade_flash")],
        all: false,
        sources: NonZeroU32::MIN,
        conflicts: Vec::new(),
        when: None,
        below: None,
        stays: false,
        modifier: declared("upgrade_flash_held"),
    };
    for unit in ["ranger", "cannon"] {
        let added = produced.added(&TypeName::named(unit));
        assert_eq!(
            added.upgrades,
            Some(UpgradesData(vec![entry.clone()])),
            "{unit}"
        );
    }
    // A modifier of each lock tag, of the upgrade's tag, and of the upgrade, which holds
    // nothing of its own.
    let modifiers = &produced.stores.modifiers;
    for tag in [
        "weapon_lock_primary",
        "weapon_lock_secondary",
        "weapon_lock_tertiary",
        "upgrade_flash_held",
    ] {
        assert_eq!(modifiers.of(tag), &ImportedModifier::tagged(&declared(tag)));
    }
    assert_eq!(modifiers.of("upgrade_flash"), &ImportedModifier::default());
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Button(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(dropped, [("Command_Trap", ButtonDropCause::NoSlot)]);
}

#[test]
fn a_special_ability_is_a_cast_of_its_unit_at_its_targets_of_its_unpack_and_its_preparation() {
    // A ranger whose capture needs an upgrade: within 5 m, of an unpack of 3000 ms and a
    // preparation of 20000, each a whole count of frames, so a windup of 23000, its power's
    // `ReloadTime` of 15000 its cooldown, and its pack of 2000 lost. A hacker's persistent hack of
    // a building: an unpack of 7300 and a preparation of 3000, then a channel of no end that
    // ticks each 333 ms, 10 frames, and winds down 5133, 154 frames, each holding the target
    // `hacked` 2000 ms. A lotus's steal of 1000 of an unpack of 6730 ms, 202 frames, so 6733,
    // and a preparation of 6000, its pack of 5800 lost; a capture of an unpack below 0 and a tank
    // hunter's charge of no object to place drop their buttons. A defender's
    // laser lock within 200 m, of a preparation of 1000 ms, attacks an enemy vehicle under the
    // lock of its `SECONDARY` slot, its persistence of 500 ms dropped as the target holds; a
    // defender of no `SECONDARY` weapon drops its button. A truck's disguise reaches its 1000000 m,
    // at any vehicle but an aircraft, a boat and a cliff jumper, and ends 100 m from its target,
    // as its stealth that disguises says; one of no such stealth drops its button. Each loss goes
    // in the order the walk meets it. The ranger's power is its capture's, which an unpause
    // names; the lotus's capture, dropped, has none, nor a power of another producer.
    const OBJECTS: &str = "\
        Object Ranger\n CommandSet = RangerSet\n\
         Behavior = SpecialAbilityUpdate M1\n  SpecialPowerTemplate = RangerCapture\n\
          StartAbilityRange = 5.0\n  UnpackTime = 3000\n  PreparationTime = 20000\n\
          PackTime = 2000\n End\nEnd\n\
        Object Hacker\n CommandSet = HackerSet\n\
         Behavior = SpecialAbilityUpdate M1\n  SpecialPowerTemplate = HackerHack\n\
          StartAbilityRange = 150.0\n  UnpackTime = 7300\n  PreparationTime = 3000\n\
          PersistentPrepTime = 333\n  PackTime = 5133\n  EffectDuration = 2000\n End\nEnd\n\
        Object Lotus\n CommandSet = LotusSet\n\
         Behavior = SpecialAbilityUpdate M1\n  SpecialPowerTemplate = LotusCash\n\
          StartAbilityRange = 150.0\n  UnpackTime = 6730\n  PreparationTime = 6000\n\
          PackTime = 5800\n  EffectValue = 1000\n End\n\
         Behavior = SpecialAbilityUpdate M2\n  SpecialPowerTemplate = LotusCapture\n\
          UnpackTime = -1\n End\n\
         Behavior = SpecialAbilityUpdate M3\n  SpecialPowerTemplate = Charge\n End\nEnd\n\
        Object Defender\n CommandSet = DefenderSet\n\
         WeaponSet\n  Conditions = None\n  Weapon = PRIMARY Rocket\n  Weapon = SECONDARY Laser\n\
          AutoChooseSources = SECONDARY NONE\n End\n\
         Behavior = SpecialAbilityUpdate M1\n  SpecialPowerTemplate = Lock\n\
          StartAbilityRange = 200.0\n  PreparationTime = 1000\n  PersistentPrepTime = 500\n\
          End\nEnd\n\
        Object Unarmed\n CommandSet = UnarmedSet\n\
         WeaponSet\n  Conditions = None\n  Weapon = PRIMARY Rocket\n End\n\
         Behavior = SpecialAbilityUpdate M1\n  SpecialPowerTemplate = Lock\n End\nEnd\n\
        Object Jammed\n CommandSet = UnarmedSet\n\
         WeaponSet\n  Conditions = None\n  Weapon = PRIMARY Rocket\n  Weapon = SECONDARY Dud\n\
          AutoChooseSources = SECONDARY NONE\n End\n\
         Behavior = SpecialAbilityUpdate M1\n  SpecialPowerTemplate = Lock\n End\nEnd\n\
        Object Truck\n CommandSet = TruckSet\n\
         Behavior = SpecialAbilityUpdate M1\n  SpecialPowerTemplate = Disguise\n\
          StartAbilityRange = 1000000.0\n End\n\
         Behavior = StealthUpdate M2\n  DisguisesAsTeam = Yes\n\
          RevealDistanceFromTarget = 100.0f\n End\nEnd\n\
        Object Faker\n CommandSet = FakerSet\n\
         Behavior = SpecialAbilityUpdate M1\n  SpecialPowerTemplate = Disguise\n End\nEnd\n";
    const SETS: &str = "\
        CommandSet RangerSet\n 1 = Command_Capture\nEnd\n\
        CommandSet HackerSet\n 1 = Command_Hack\nEnd\n\
        CommandSet LotusSet\n 1 = Command_Cash\n 2 = Command_Seize\n 3 = Command_Charge\nEnd\n\
        CommandSet DefenderSet\n 1 = Command_Lock\nEnd\n\
        CommandSet UnarmedSet\n 1 = Command_Lock\nEnd\n\
        CommandSet TruckSet\n 1 = Command_Disguise\nEnd\n\
        CommandSet FakerSet\n 1 = Command_Disguise\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Capture\n Command = SPECIAL_POWER\n SpecialPower = RangerCapture\n\
         Options = NEED_TARGET_ENEMY_OBJECT NEED_UPGRADE\n Upgrade = Upgrade_Capture\nEnd\n\
        CommandButton Command_Hack\n Command = SPECIAL_POWER\n SpecialPower = HackerHack\nEnd\n\
        CommandButton Command_Cash\n Command = SPECIAL_POWER\n SpecialPower = LotusCash\nEnd\n\
        CommandButton Command_Seize\n Command = SPECIAL_POWER\n SpecialPower = LotusCapture\nEnd\n\
        CommandButton Command_Charge\n Command = SPECIAL_POWER\n SpecialPower = Charge\nEnd\n\
        CommandButton Command_Lock\n Command = SPECIAL_POWER\n SpecialPower = Lock\nEnd\n\
        CommandButton Command_Disguise\n Command = SPECIAL_POWER\n SpecialPower = Disguise\nEnd\n";
    const POWERS: &str = "\
        SpecialPower RangerCapture\n Enum = SPECIAL_INFANTRY_CAPTURE_BUILDING\n\
         ReloadTime = 15000\nEnd\n\
        SpecialPower HackerHack\n Enum = SPECIAL_HACKER_DISABLE_BUILDING\n ReloadTime = 500\nEnd\n\
        SpecialPower LotusCash\n Enum = SPECIAL_BLACKLOTUS_STEAL_CASH_HACK\n ReloadTime = 2000\nEnd\n\
        SpecialPower LotusCapture\n Enum = SPECIAL_BLACKLOTUS_CAPTURE_BUILDING\nEnd\n\
        SpecialPower Charge\n Enum = SPECIAL_TANKHUNTER_TNT_ATTACK\nEnd\n\
        SpecialPower Lock\n Enum = SPECIAL_MISSILE_DEFENDER_LASER_GUIDED_MISSILES\nEnd\n\
        SpecialPower Disguise\n Enum = SPECIAL_DISGUISE_AS_VEHICLE\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    rules.powers.read(POWERS.as_bytes()).unwrap();
    let weapons = "Weapon Rocket\n AttackRange = 300\n DelayBetweenShots = 1000\nEnd\n\
        Weapon Laser\n AttackRange = 300\n DelayBetweenShots = 1000\nEnd\n\
        Weapon Dud\n AttackRange = 300\nEnd\n";
    rules.weapons.read(weapons.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for object in [
        "Ranger", "Hacker", "Lotus", "Defender", "Unarmed", "Jammed", "Truck", "Faker",
    ] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let produced = Produced::of(&rules, names, Additions::default());
    let rules_names = &rules.names;
    let held = Some(TagFilterData::new([FilterTag {
        name: declared("upgrade_capture_held"),
        negated: false,
    }]));
    let made = [
        (
            "ranger",
            "capture_ranger",
            held,
            AbilityCast {
                targeting: Targeting::Unit(rules_names.captured.to_vec()),
                range: ActionRange::meters(Num::int(5)),
                windup_ms: 23_000,
                reload_ms: 15_000,
                persists: None,
                effect: AbilityEffect::Capture {
                    team: None,
                    modifier: None,
                },
                withdraw: None,
                spending: Spending::Kept,
                kind: AbilityKind::Cast,
            },
        ),
        (
            "hacker",
            "hack_building_hacker",
            None,
            AbilityCast {
                targeting: Targeting::Unit(rules_names.hacked_structures.to_vec()),
                range: ActionRange::meters(Num::int(150)),
                windup_ms: 10_300,
                reload_ms: 500,
                persists: Some(Persistence {
                    tick_ms: 333,
                    pack_ms: 5133,
                }),
                effect: AbilityEffect::Hack {
                    modifier: declared("hacked"),
                    duration_ms: 2000,
                },
                withdraw: None,
                spending: Spending::Kept,
                kind: AbilityKind::Cast,
            },
        ),
        (
            "lotus",
            "steal_cash_lotus",
            None,
            AbilityCast {
                targeting: Targeting::Unit(vec![rules_names.robbed.clone()]),
                range: ActionRange::meters(Num::int(150)),
                windup_ms: 12_733,
                reload_ms: 2000,
                persists: None,
                effect: AbilityEffect::Steal {
                    resource: declared("money"),
                    amount: 1000,
                },
                withdraw: None,
                spending: Spending::Kept,
                kind: AbilityKind::Cast,
            },
        ),
        (
            "defender",
            "laser_lock_defender",
            None,
            AbilityCast {
                targeting: Targeting::Unit(vec![FilterData::parse("enemies:vehicle").unwrap()]),
                range: ActionRange::meters(Num::int(200)),
                windup_ms: 1000,
                reload_ms: 0,
                persists: None,
                effect: AbilityEffect::Attack {
                    modifier: declared("weapon_lock_secondary"),
                },
                withdraw: None,
                spending: Spending::Kept,
                kind: AbilityKind::Cast,
            },
        ),
        (
            "truck",
            "disguise_truck",
            None,
            AbilityCast {
                targeting: Targeting::Unit(vec![
                    FilterData::parse("all:vehicle:!aircraft:!boat:!cliff_jumper").unwrap(),
                ]),
                range: ActionRange::meters(Num::int(1_000_000)),
                windup_ms: 0,
                reload_ms: 0,
                persists: None,
                effect: AbilityEffect::Disguise {
                    reveal_range: Distance::new(Num::int(100)),
                },
                withdraw: None,
                spending: Spending::Kept,
                kind: AbilityKind::Cast,
            },
        ),
    ];
    for (unit, id, when, cast) in made {
        let id = declared(id);
        let commands = produced.stores.additions.commands(&TypeName::named(unit));
        assert_eq!(commands, std::slice::from_ref(&id), "{unit}");
        let expected = ImportedAction {
            keys: cast.keys(when, Some(&action_message(&id))),
            made: MadeSection::Ability(cast),
        };
        assert_eq!(produced.import.actions[&id], expected, "{unit}");
    }
    let power = |unit, power| produced.import.power_action(&TypeName::named(unit), power);
    assert_eq!(
        power("ranger", "RangerCapture"),
        Some(&declared("capture_ranger"))
    );
    assert_eq!(power("lotus", "LotusCapture"), None);
    assert_eq!(power("hacker", "RangerCapture"), None);
    let table = |id: &str| Toml::write(&produced.import.actions[&declared(id)].table());
    let capture = table("capture_ranger");
    for line in [
        "windup_ms = 23000",
        "cooldown_ms = 15000",
        "starts_cooling = true",
        "cooldown_waits = true",
        "range = \"5\"",
        "when = \"all:upgrade_capture_held\"",
        "[[on_resolve]]\n\n[on_resolve.capture]",
    ] {
        assert!(capture.contains(line), "{line} of {capture}");
    }
    assert!(!capture.contains("cooldown_holder"), "{capture}");
    assert!(!capture.contains("channel"), "{capture}");
    let hack = table("hack_building_hacker");
    let held = "duration_ms = 2000\nid = \"hacked\"";
    for line in [
        "[channel]\ndamage_interrupts = false\ntick_ms = 333\nwind_down_ms = 5133",
        &format!("[on_resolve.modifier]\n{held}"),
        &format!("[on_channel_tick.modifier]\n{held}"),
    ] {
        assert!(hack.contains(line), "{line} of {hack}");
    }
    let steal = table("steal_cash_lotus");
    let line = "[on_resolve.steal]\namount = 1000\nname = \"money\"";
    assert!(steal.contains(line), "{line} of {steal}");
    let lock = table("laser_lock_defender");
    let line = "[on_resolve.attack]\nmodifier = \"weapon_lock_secondary\"";
    assert!(lock.contains(line), "{line} of {lock}");
    assert!(!lock.contains("channel"), "{lock}");
    let disguise = table("disguise_truck");
    let line = "[on_resolve.disguise]\nreveal_range = ";
    assert!(disguise.contains(line), "{line} of {disguise}");
    assert_eq!(
        produced.stores.modifiers.of("weapon_lock_secondary"),
        &ImportedModifier::tagged(&declared("weapon_lock_secondary"))
    );
    assert_eq!(
        produced.stores.modifiers.of("hacked"),
        &ImportedModifier::tagged(&declared("disabled"))
    );
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Power(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Command_Disguise", PowerDropCause::Disguise),
            ("Command_Lock", PowerDropCause::LaserLock),
            ("Lotus", PowerDropCause::AbilityPack),
            ("Command_Seize", PowerDropCause::AbilityNumber),
            ("Command_Charge", PowerDropCause::Charge),
            ("Ranger", PowerDropCause::AbilityPack),
        ]
    );
    // A lock whose weapon drops, of no delay between its shots, drops too, as its cast would fire
    // nothing.
    for unit in ["unarmed", "jammed"] {
        let commands = produced.stores.additions.commands(&TypeName::named(unit));
        assert!(commands.is_empty(), "{unit}");
    }
}

#[test]
fn a_charge_is_a_cast_that_plants_its_object_on_its_target_and_a_remote_one_detonates() {
    // A colonel's remote charge, of a target, plants its object, tethered to him as his charges do
    // not outlive him, after an unpack of 5500 ms, within touch, 0 m, on an enemy or a neutral
    // building or vehicle, and he then withdraws 100 m from it, its flee; its button of no target
    // detonates them at once, as it skips its unpack with no target, and withdraws from nothing.
    // His timed charge plants one of a 20000 ms life that dies at its end, not tethered, as they
    // outlive him, and withdraws its own flee, 50 m. A hunter's TNT, ready again after 7500 ms,
    // plants one of 10000 ms within 5 m, on no aircraft, and a rebel's booby trap, a trap, on an
    // allied or a neutral building within 5 m; each trips the traps on its target. A detonation of
    // a timed charge drops its button, and so does a charge of no object a file defines, and one
    // of a flee below 0, which the original's walks through its target.
    const OBJECTS: &str = "\
        Object Colonel\n CommandSet = ColonelSet\n\
         Behavior = SpecialAbilityUpdate M1\n  SpecialPowerTemplate = Remote\n\
          StartAbilityRange = 0.0\n  UnpackTime = 5500\n  SkipPackingWithNoTarget = Yes\n\
          SpecialObject = RemoteBomb\n  SpecialObjectsPersistWhenOwnerDies = No\n\
          FleeRangeAfterCompletion = 100.0\n End\n\
         Behavior = SpecialAbilityUpdate M2\n  SpecialPowerTemplate = Timed\n\
          StartAbilityRange = 0.0\n  UnpackTime = 5500\n  SpecialObject = TimedBomb\n\
          SpecialObjectsPersistWhenOwnerDies = Yes\n  FleeRangeAfterCompletion = 50.0\n End\n\
         Behavior = SpecialAbilityUpdate M3\n  SpecialPowerTemplate = Lost\n\
          SpecialObject = Nothing\n End\n\
         Behavior = SpecialAbilityUpdate M4\n  SpecialPowerTemplate = Back\n\
          SpecialObject = TimedBomb\n  FleeRangeAfterCompletion = -50.0\n End\nEnd\n\
        Object Hunter\n CommandSet = HunterSet\n\
         Behavior = SpecialAbilityUpdate M1\n  SpecialPowerTemplate = Tnt\n\
          StartAbilityRange = 5.0\n  SpecialObject = Sticky\n\
          SpecialObjectsPersistWhenOwnerDies = Yes\n End\n\
         Behavior = SpecialAbilityUpdate M2\n  SpecialPowerTemplate = Trap\n\
          StartAbilityRange = 5.0\n  SpecialObject = Booby\n\
          SpecialObjectsPersistWhenOwnerDies = Yes\n End\nEnd\n\
        Object Booby\n Body = HighlanderBody B\n  MaxHealth = 1.0\n End\n\
         Behavior = StickyBombUpdate S\n  GeometryBasedDamageWeapon = BoobyBlast\n End\nEnd\n\
        Object RemoteBomb\n Body = HighlanderBody B\n  MaxHealth = 1.0\n End\n\
         Behavior = StickyBombUpdate S\n End\nEnd\n\
        Object TimedBomb\n Body = HighlanderBody B\n  MaxHealth = 1.0\n End\n\
         Behavior = LifetimeUpdate L\n  MinLifetime = 20000\n  MaxLifetime = 20000\n End\n\
         Behavior = StickyBombUpdate S\n End\nEnd\n\
        Object Sticky\n Body = HighlanderBody B\n  MaxHealth = 1.0\n End\n\
         Behavior = LifetimeUpdate L\n  MinLifetime = 10000\n  MaxLifetime = 10000\n End\n\
         Behavior = StickyBombUpdate S\n End\nEnd\n";
    const SETS: &str = "\
        CommandSet ColonelSet\n 1 = Command_Remote\n 2 = Command_Detonate\n\
         3 = Command_Timed\n 4 = Command_TimedBlow\n 5 = Command_Lost\n 6 = Command_Back\nEnd\n\
        CommandSet HunterSet\n 1 = Command_Tnt\n 2 = Command_Trap\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Remote\n Command = SPECIAL_POWER\n SpecialPower = Remote\n\
         Options = NEED_TARGET_ENEMY_OBJECT NEED_TARGET_NEUTRAL_OBJECT\nEnd\n\
        CommandButton Command_Detonate\n Command = SPECIAL_POWER\n SpecialPower = Remote\nEnd\n\
        CommandButton Command_Timed\n Command = SPECIAL_POWER\n SpecialPower = Timed\n\
         Options = NEED_TARGET_ENEMY_OBJECT NEED_TARGET_NEUTRAL_OBJECT\nEnd\n\
        CommandButton Command_TimedBlow\n Command = SPECIAL_POWER\n SpecialPower = Timed\nEnd\n\
        CommandButton Command_Lost\n Command = SPECIAL_POWER\n SpecialPower = Lost\n\
         Options = NEED_TARGET_ENEMY_OBJECT\nEnd\n\
        CommandButton Command_Back\n Command = SPECIAL_POWER\n SpecialPower = Back\n\
         Options = NEED_TARGET_ENEMY_OBJECT\nEnd\n\
        CommandButton Command_Tnt\n Command = SPECIAL_POWER\n SpecialPower = Tnt\n\
         Options = NEED_TARGET_ENEMY_OBJECT NEED_TARGET_NEUTRAL_OBJECT\nEnd\n\
        CommandButton Command_Trap\n Command = SPECIAL_POWER\n SpecialPower = Trap\n\
         Options = NEED_TARGET_NEUTRAL_OBJECT NEED_TARGET_ALLY_OBJECT\nEnd\n";
    const POWERS: &str = "\
        SpecialPower Remote\n Enum = SPECIAL_REMOTE_CHARGES\nEnd\n\
        SpecialPower Timed\n Enum = SPECIAL_TIMED_CHARGES\nEnd\n\
        SpecialPower Lost\n Enum = SPECIAL_TIMED_CHARGES\nEnd\n\
        SpecialPower Back\n Enum = SPECIAL_TIMED_CHARGES\nEnd\n\
        SpecialPower Tnt\n Enum = SPECIAL_TANKHUNTER_TNT_ATTACK\n ReloadTime = 7500\nEnd\n\
        SpecialPower Trap\n Enum = SPECIAL_BOOBY_TRAP\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    rules.powers.read(POWERS.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for object in ["Colonel", "Hunter"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let produced = Produced::of(&rules, names, Additions::default());
    let targets = |tags: &str| {
        let filters = ["hostiles", "neutrals"]
            .into_iter()
            .flat_map(|relations| {
                [
                    format!("{relations}:structure"),
                    format!("{relations}:vehicle{tags}"),
                ]
            })
            .map(|filter| FilterData::parse(&filter).unwrap());
        Targeting::Unit(filters.collect())
    };
    let plant = |unit_type: &str, life_ms: Option<[u64; 2]>, tethered| AbilityEffect::Plant {
        unit_type: declared(unit_type),
        stick: Stick::Rider,
        life_ms,
        tethered,
    };
    let buildings = ["allies:structure", "neutrals:structure"];
    let buildings = buildings.map(|filter| FilterData::parse(filter).unwrap());
    let cast = |targeting, range, windup_ms, reload_ms, effect| AbilityCast {
        targeting,
        range,
        windup_ms,
        reload_ms,
        persists: None,
        effect,
        withdraw: None,
        spending: Spending::Kept,
        kind: AbilityKind::Cast,
    };
    let touch = ActionRange::meters(Num::ZERO);
    let withdraw = |meters: i64| Some(Distance::new(Num::int(meters)).unwrap());
    let made = [
        (
            "remote_charge_colonel",
            AbilityCast {
                withdraw: withdraw(100),
                ..cast(
                    targets(""),
                    touch,
                    5500,
                    0,
                    plant("remotebomb", None, Some(Tether::Leaves)),
                )
            },
        ),
        (
            "detonate_colonel",
            cast(
                Targeting::None,
                ActionRange::Global,
                0,
                0,
                AbilityEffect::Detonate {
                    unit_type: declared("remotebomb"),
                },
            ),
        ),
        (
            "timed_charge_colonel",
            AbilityCast {
                withdraw: withdraw(50),
                ..cast(
                    targets(""),
                    touch,
                    5500,
                    0,
                    plant("timedbomb", Some([20_000; 2]), None),
                )
            },
        ),
        (
            "tnt_hunter",
            cast(
                targets(":!aircraft"),
                ActionRange::meters(Num::int(5)),
                0,
                7500,
                plant("sticky", Some([10_000; 2]), None),
            ),
        ),
        (
            "booby_trap_hunter",
            cast(
                Targeting::Unit(buildings.into()),
                ActionRange::meters(Num::int(5)),
                0,
                0,
                AbilityEffect::Plant {
                    unit_type: declared("booby"),
                    stick: Stick::Trap,
                    life_ms: None,
                    tethered: None,
                },
            ),
        ),
    ];
    for (id, cast) in made {
        let id = declared(id);
        let expected = ImportedAction {
            keys: cast.keys(None, Some(&action_message(&id))),
            made: MadeSection::Ability(cast),
        };
        assert_eq!(produced.import.actions[&id], expected, "{id}");
    }
    assert_eq!(
        produced
            .stores
            .additions
            .commands(&TypeName::named("colonel")),
        [
            "remote_charge_colonel",
            "detonate_colonel",
            "timed_charge_colonel"
        ]
        .map(declared)
    );
    let table = |id: &str| Toml::write(&produced.import.actions[&declared(id)].table());
    let remote = table("remote_charge_colonel");
    for line in [
        "trips = true",
        "[on_resolve.spawn]\nstick = \"rider\"\ntethered = \"leaves\"\nunit_type = \"remotebomb\"",
    ] {
        assert!(remote.contains(line), "{line} of {remote}");
    }
    let detonate = table("detonate_colonel");
    assert!(!detonate.contains("trips"), "{detonate}");
    assert!(!detonate.contains("withdraw"), "{detonate}");
    for line in [
        "targeting = \"none\"",
        "[[on_resolve]]\nto = \"source\"\n\n[on_resolve.end_tethered]\nend = \"dies\"\nunit_type = \"remotebomb\"",
    ] {
        assert!(detonate.contains(line), "{line} of {detonate}");
    }
    let timed = table("timed_charge_colonel");
    for line in [
        "[on_resolve.spawn]\ndies = true\nduration_ms = 20000\nstick = \"rider\"\nunit_type = \"timedbomb\"",
        "[[on_resolve]]\n\n[on_resolve.withdraw]\ndistance = \"50\"",
    ] {
        assert!(timed.contains(line), "{line} of {timed}");
    }
    let trap = table("booby_trap_hunter");
    let line = "[on_resolve.spawn]\nstick = \"trap\"\nunit_type = \"booby\"";
    assert!(trap.contains(line), "{line} of {trap}");
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Power(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Command_TimedBlow", PowerDropCause::Charge),
            ("Command_Lost", PowerDropCause::Charge),
            ("Command_Back", PowerDropCause::AbilityNumber),
        ]
    );
}

#[test]
fn a_helix_bomb_is_a_cast_at_a_point_that_drops_its_bomb_from_where_it_stands() {
    // A helix's napalm bomb, ready again after 10000 ms, is a cast at a point within 3 m, of
    // its unpack of 500 ms, whose delivery is its bomb of its own type: from rest under the
    // game's gravity of 64, with no drag, as its special object falls with no airborne friction,
    // to its height death at 1 m, its type's speed 64 ÷ 0.1 = 640 m/s. Its power starts paused,
    // so it is cast only once its unpause's tag holds. Its persistence, which drops again as its
    // power recharges, is a loss. A bomb of no object a file defines drops its button.
    const OBJECTS: &str = "\
        Object Helix\n CommandSet = HelixSet\n\
         Behavior = SpecialAbility M0\n  SpecialPowerTemplate = Napalm\n  StartsPaused = Yes\n End\n\
         Behavior = SpecialAbilityUpdate M1\n  SpecialPowerTemplate = Napalm\n\
          StartAbilityRange = 3.0\n  UnpackTime = 500\n  SpecialObject = NapalmBomb\n\
          PersistentPrepTime = 100\n  PersistenceRequiresRecharge = Yes\n End\n\
         Behavior = SpecialAbilityUpdate M2\n  SpecialPowerTemplate = Dud\n\
          SpecialObject = Nothing\n End\nEnd\n\
        Object NapalmBomb\n KindOf = PROJECTILE\n\
         Body = ActiveBody B\n  MaxHealth = 100.0\n End\n\
         Behavior = PhysicsBehavior M2\n  AerodynamicFriction = 0.1\n End\n\
         Behavior = HeightDieUpdate M4\n  TargetHeight = 1.0\n End\n\
         Behavior = FireWeaponWhenDeadBehavior M5\n  DeathWeapon = NapalmWeapon\n\
          StartsActive = Yes\n End\nEnd\n";
    const SETS: &str = "CommandSet HelixSet\n 1 = Command_Napalm\n 2 = Command_Dud\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Napalm\n Command = SPECIAL_POWER\n SpecialPower = Napalm\n\
         Options = NEED_TARGET_POS\nEnd\n\
        CommandButton Command_Dud\n Command = SPECIAL_POWER\n SpecialPower = Dud\n\
         Options = NEED_TARGET_POS\nEnd\n";
    const POWERS: &str = "\
        SpecialPower Napalm\n Enum = SPECIAL_HELIX_NAPALM_BOMB\n ReloadTime = 10000\nEnd\n\
        SpecialPower Dud\n Enum = SPECIAL_HELIX_NAPALM_BOMB\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    rules.powers.read(POWERS.as_bytes()).unwrap();
    rules.game_data.gravity = -64.0;
    let mut names = ImportNames::default();
    let helix = rules.objects.named("Helix").unwrap();
    names.unit_type(helix, &rules).unwrap();
    let produced = Produced::of(&rules, names, Additions::default());
    let id = declared("drop_bomb_helix");
    let cast = AbilityCast {
        targeting: Targeting::Point,
        range: ActionRange::meters(Num::int(3)),
        windup_ms: 500,
        reload_ms: 10_000,
        persists: None,
        effect: AbilityEffect::Drop {
            bomb: declared("napalmbomb"),
        },
        withdraw: None,
        spending: Spending::Kept,
        kind: AbilityKind::Cast,
    };
    let unpaused = TagFilterData::new([FilterTag {
        name: declared("drop_bomb_helix_unpause"),
        negated: false,
    }]);
    let expected = ImportedAction {
        keys: cast.keys(Some(unpaused), Some(&action_message(&id))),
        made: MadeSection::Ability(cast),
    };
    assert_eq!(produced.import.actions[&id], expected);
    let table = Toml::write(&produced.import.actions[&id].table());
    assert!(
        table.contains("[delivery]\nprojectile = \"napalmbomb\""),
        "{table}"
    );
    assert!(!table.contains("on_resolve"), "{table}");
    let fall = FreeFallData::new(Num::int(64), Num::ONE).unwrap();
    let flight = ProjectileData::new(
        Num::int(640),
        Num::ZERO,
        ProjectileHits::Nothing,
        ProjectileFlightData::Fall(fall.drag(FallDrag::None)),
    )
    .unwrap();
    let bomb = rules.objects.named("NapalmBomb").unwrap();
    assert!(produced.types.contains(&TypeName::named("napalmbomb")));
    assert_eq!(StrikeDrop::fall(bomb, &rules, FallDrag::None), Ok(flight));
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Power(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Helix", PowerDropCause::BombRepeat),
            ("Command_Dud", PowerDropCause::Bomb),
        ]
    );
}

#[test]
fn a_sabotage_and_a_hijack_are_casts_that_spend_their_unit() {
    // A saboteur of six modules, in its order: a power plant's power cut 30000 ms, a superweapon's
    // and a strategy center's powers and a command center's recharged, a supply center's 1000
    // cash stolen, a barracks', a war factory's and an airfield's hack of 30000 ms but an
    // aircraft carrier's, and a fake's damage of the most life of a fake, 1000.5 and 400, so
    // 1001, unresistable: a case for each building, at a hostile structure of its tag not under
    // construction, within a cell's 10 m, then the saboteur leaves. A spy's internet center's
    // hack of 15000 ms leaves its hackers inside alone, a loss; a thug of no module drops its
    // button. A hijacker's hijack captures a hostile vehicle within touch but one no capture
    // takes, an aircraft, a boat, a drone, a hijacked one or a transport that holds riders, each a
    // negated tag, the last as either of no transport or of no riders, and marks it `hijacked`,
    // then the hijacker leaves; one whose
    // module forbids a kind of no tag, a projectile, drops its button, as one of no module. A
    // terrorist's car bomb captures for his side an allied or a neutral vehicle within touch of a
    // set of `CARBOMB`, no car bomb yet, neither an aircraft nor a boat, which then holds the
    // modifier `car_bomb` of the set's tag, of no end, and the terrorist leaves; a bomber of no
    // module drops its button.
    const OBJECTS: &str = "\
        Object Terrorist\n CommandSet = CarBombSet\n\
         Behavior = ConvertToCarBombCrateCollide M1\n  RequiredKindOf = VEHICLE\n End\nEnd\n\
        Object Bomber\n CommandSet = CarBombSet\nEnd\n\
        Object Hijacker\n CommandSet = HijackSet\n\
         Behavior = ConvertToHijackedVehicleCrateCollide M1\n  RequiredKindOf = VEHICLE\n End\nEnd\n\
        Object Carjacker\n CommandSet = HijackSet\n\
         Behavior = ConvertToHijackedVehicleCrateCollide M1\n  RequiredKindOf = VEHICLE\n\
          ForbiddenKindOf = PROJECTILE\n End\nEnd\n\
        Object Walker\n CommandSet = HijackSet\nEnd\n\
        Object Saboteur\n CommandSet = SabotageSet\n\
         Behavior = SabotagePowerPlantCrateCollide M1\n  SabotagePowerDuration = 30000\n End\n\
         Behavior = SabotageSuperweaponCrateCollide M2\n End\n\
         Behavior = SabotageCommandCenterCrateCollide M3\n End\n\
         Behavior = SabotageSupplyCenterCrateCollide M4\n  StealCashAmount = 1000\n End\n\
         Behavior = SabotageMilitaryFactoryCrateCollide M5\n  SabotageDuration = 30000\n End\n\
         Behavior = SabotageFakeBuildingCrateCollide M6\n End\nEnd\n\
        Object Spy\n CommandSet = SabotageSet\n\
         Behavior = SabotageInternetCenterCrateCollide M1\n  SabotageDuration = 15000\n End\nEnd\n\
        Object Thug\n CommandSet = SabotageSet\nEnd\n\
        Object FakeCenter\n KindOf = STRUCTURE FS_FAKE\n\
         Body = ActiveBody M1\n  MaxHealth = 1000.5\n End\nEnd\n\
        Object FakeBarracks\n KindOf = STRUCTURE FS_FAKE\n\
         Body = ActiveBody M1\n  MaxHealth = 400\n End\nEnd\n";
    const SETS: &str = "CommandSet SabotageSet\n 1 = Command_Sabotage\nEnd\n\
        CommandSet HijackSet\n 1 = Command_Hijack\nEnd\n\
        CommandSet CarBombSet\n 1 = Command_CarBomb\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Sabotage\n Command = SABOTAGE_BUILDING\n\
         Options = NEED_TARGET_ENEMY_OBJECT\nEnd\n\
        CommandButton Command_Hijack\n Command = HIJACK_VEHICLE\n\
         Options = NEED_TARGET_ENEMY_OBJECT\nEnd\n\
        CommandButton Command_CarBomb\n Command = CONVERT_TO_CARBOMB\n\
         Options = NEED_TARGET_ALLY_OBJECT NEED_TARGET_NEUTRAL_OBJECT\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    let objects = [
        "Saboteur",
        "Spy",
        "Thug",
        "Hijacker",
        "Carjacker",
        "Walker",
        "Terrorist",
        "Bomber",
    ];
    for object in objects {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let produced = Produced::of(&rules, names, Additions::default());
    let filter = |text: &str| FilterData::parse(text).unwrap();
    let when = |text: &str| filter(text).tags;
    let case = |tags: &str, effect: AbilityEffect| EffectCase {
        when: TagFilterData::new(when(tags)),
        effect,
    };
    let hack = |duration_ms| AbilityEffect::Hack {
        modifier: declared("hacked"),
        duration_ms,
    };
    let sabotage = |cases: Vec<EffectCase>| {
        let targets = cases.iter().map(|case| {
            let mut tags = when("all:structure");
            tags.extend(case.when.filter().tags.iter().cloned());
            tags.extend(when("all:!constructing"));
            FilterData {
                relations: RelationSet::Hostiles,
                tags,
            }
        });
        AbilityCast {
            targeting: Targeting::Unit(targets.collect()),
            range: ActionRange::meters(Num::int(10)),
            windup_ms: 0,
            reload_ms: 0,
            persists: None,
            effect: AbilityEffect::First(cases),
            withdraw: None,
            spending: Spending::Spent,
            kind: AbilityKind::Cast,
        }
    };
    let saboteur = sabotage(vec![
        case(
            "all:power_plant",
            AbilityEffect::Outage {
                duration_ms: 30_000,
            },
        ),
        case("all:superweapon", AbilityEffect::Recharge),
        case("all:strategy_center", AbilityEffect::Recharge),
        case("all:command_center", AbilityEffect::Recharge),
        case(
            "all:supply_center",
            AbilityEffect::Steal {
                resource: declared("money"),
                amount: 1000,
            },
        ),
        case("all:barracks:!aircraft_carrier", hack(30_000)),
        case("all:war_factory:!aircraft_carrier", hack(30_000)),
        case("all:airfield:!aircraft_carrier", hack(30_000)),
        case(
            "all:fake_building",
            AbilityEffect::Damage {
                kind: declared("unresistable"),
                amount: 1001,
            },
        ),
    ]);
    let spy = sabotage(vec![case("all:internet_center", hack(15_000))]);
    let hijacker = AbilityCast {
        targeting: Targeting::Unit(
            ["transport", "holding"]
                .map(|last| {
                    let vehicle =
                        "hostiles:vehicle:!immune_to_capture:!aircraft:!boat:!drone:!hijacked";
                    filter(&format!("{vehicle}:!{last}"))
                })
                .into(),
        ),
        effect: AbilityEffect::Capture {
            team: None,
            modifier: Some(declared("hijacked")),
        },
        ..sabotage(Vec::new())
    };
    let Targeting::Unit(sabotaged) = &saboteur.targeting else {
        panic!("{:?}", saboteur.targeting);
    };
    assert_eq!(
        filter("hostiles:structure:power_plant:!constructing"),
        sabotaged[0]
    );
    let terrorist = AbilityCast {
        targeting: Targeting::Unit(
            ["allies", "neutrals"]
                .map(|relations| {
                    filter(&format!(
                        "{relations}:vehicle:car_bombable:!set_car_bomb:!aircraft:!boat"
                    ))
                })
                .into(),
        ),
        effect: AbilityEffect::Capture {
            team: None,
            modifier: Some(declared("car_bomb")),
        },
        ..sabotage(Vec::new())
    };
    let made = [
        ("sabotage", "saboteur", saboteur),
        ("sabotage", "spy", spy),
        ("hijack", "hijacker", hijacker),
        ("car_bomb", "terrorist", terrorist),
    ];
    for (kind, unit, cast) in made {
        let id = declared(&format!("{kind}_{unit}"));
        let commands = produced.stores.additions.commands(&TypeName::named(unit));
        assert_eq!(commands, std::slice::from_ref(&id), "{unit}");
        let expected = ImportedAction {
            keys: cast.keys(None, Some(&action_message(&id))),
            made: MadeSection::Ability(cast),
        };
        assert_eq!(produced.import.actions[&id], expected, "{unit}");
    }
    let table = Toml::write(&produced.import.actions[&declared("sabotage_saboteur")].table());
    for line in [
        "range = \"10\"",
        "[[on_resolve.first]]\nwhen = \"all:power_plant\"\n\n[[on_resolve.first.then]]\n\n\
         [on_resolve.first.then.outage]\nduration_ms = 30000",
        "[on_resolve.first.then.recharge]",
        "[on_resolve.first.then.damage]\namount = 1001\nkind = \"unresistable\"",
        "[[on_resolve]]\nto = \"source\"\n\n[on_resolve.remove]",
    ] {
        assert!(table.contains(line), "{line} of {table}");
    }
    assert!(!table.contains("windup_ms"), "{table}");
    let table = Toml::write(&produced.import.actions[&declared("hijack_hijacker")].table());
    assert!(
        table.ends_with(
            "[[on_resolve]]\n\n[on_resolve.capture]\n\n[[on_resolve]]\n\n\
             [on_resolve.modifier]\nid = \"hijacked\"\n\n[[on_resolve]]\nto = \"source\"\n\n\
             [on_resolve.remove]\n"
        ),
        "{table}"
    );
    let table = Toml::write(&produced.import.actions[&declared("car_bomb_terrorist")].table());
    assert!(
        table.ends_with(
            "[[on_resolve]]\n\n[on_resolve.capture]\n\n[[on_resolve]]\n\n\
             [on_resolve.modifier]\nid = \"car_bomb\"\n\n[[on_resolve]]\nto = \"source\"\n\n\
             [on_resolve.remove]\n"
        ),
        "{table}"
    );
    assert_eq!(
        produced.stores.modifiers.of("hacked"),
        &ImportedModifier::tagged(&declared("disabled"))
    );
    assert_eq!(
        produced.stores.modifiers.of("car_bomb"),
        &ImportedModifier::tagged(&declared("set_car_bomb"))
    );
    assert_eq!(
        produced.stores.modifiers.of("hijacked"),
        &ImportedModifier::tagged(&declared("hijacked"))
    );
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Power(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Command_CarBomb", PowerDropCause::CarBomb),
            ("Command_Hijack", PowerDropCause::Hijack),
            ("Spy", PowerDropCause::SabotageLeftover),
            ("Command_Sabotage", PowerDropCause::Sabotage),
        ]
    );
    for unit in ["carjacker", "walker", "thug", "bomber"] {
        let commands = produced.stores.additions.commands(&TypeName::named(unit));
        assert!(commands.is_empty(), "{unit}");
    }
}

#[test]
fn a_pilots_shot_is_a_cast_that_leaves_its_vehicle_unmanned_for_any_infantry_to_crew() {
    // A sniper's button fires its secondary weapon, which no source chooses, of a clip of one
    // shot that kills a pilot, 225 m off, reloaded in 30000 ms, after a pre-attack of 100 ms: a
    // cast at a hostile vehicle neither a drone, airborne nor unmanned, whose resolve gives it the
    // neutral team and the modifier `unmanned`, of the tags `disabled` and `unmanned`, of no end.
    // A grenadier's button fires its primary weapon, which its source chooses, and a gunner's
    // fires a weapon of damage: each drops its button. A tank gets the crew's use, which any
    // infantry runs while it is unmanned, within a cell's 10 m, capturing it, purging its
    // modifier and spending its user; a drone gets none. With no shot at a pilot, a neutron blast
    // leaves a vehicle unmanned too, so a tank still gets the crew's use and the mode the
    // modifier; with neither, none (09-zero-hour.md, The neutron blast is a detonation of cases).
    const OBJECTS: &str = "\
        Object Sniper\n CommandSet = SnipeSet\n KindOf = INFANTRY\n\
         WeaponSet\n  Conditions = None\n  Weapon = PRIMARY Rifle\n  Weapon = SECONDARY Snipe\n\
          AutoChooseSources = SECONDARY NONE\n End\nEnd\n\
        Object Grenadier\n CommandSet = SnipeSet\n\
         WeaponSet\n  Conditions = None\n  Weapon = SECONDARY Snipe\n End\nEnd\n\
        Object Gunner\n CommandSet = SnipeSet\n\
         WeaponSet\n  Conditions = None\n  Weapon = SECONDARY Rifle\n\
          AutoChooseSources = SECONDARY NONE\n End\nEnd\n\
        Object Tank\n KindOf = VEHICLE\nEnd\n\
        Object Drone\n KindOf = VEHICLE DRONE\nEnd\n";
    const WEAPONS: &str = "\
        Weapon Rifle\n PrimaryDamage = 5\n AttackRange = 100\n DelayBetweenShots = 100\nEnd\n\
        Weapon Snipe\n PrimaryDamage = 1\n AttackRange = 225\n DamageType = KILL_PILOT\n\
         ClipSize = 1\n ClipReloadTime = 30000\n PreAttackDelay = 100\nEnd\n";
    const SETS: &str = "CommandSet SnipeSet\n 1 = Command_Snipe\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Snipe\n Command = FIRE_WEAPON\n WeaponSlot = SECONDARY\n\
         Options = NEED_TARGET_ENEMY_OBJECT\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.weapons.read(WEAPONS.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for object in ["Sniper", "Grenadier", "Gunner", "Tank", "Drone"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let produced = Produced::of(&rules, names, Additions::default());
    let filter = |text: &str| FilterData::parse(text).unwrap();
    let snipe = AbilityCast {
        targeting: Targeting::Unit(vec![filter(
            "hostiles:vehicle:!drone:!air_target:!unmanned",
        )]),
        range: ActionRange::meters(Num::int(225)),
        windup_ms: 100,
        reload_ms: 30_000,
        persists: None,
        effect: AbilityEffect::Capture {
            team: Some(declared("neutral")),
            modifier: Some(declared("unmanned")),
        },
        withdraw: None,
        spending: Spending::Kept,
        kind: AbilityKind::Shot,
    };
    let id = declared("snipe_sniper");
    let commands = produced
        .stores
        .additions
        .commands(&TypeName::named("sniper"));
    assert_eq!(commands, std::slice::from_ref(&id));
    let expected = ImportedAction {
        keys: snipe.keys(None, Some(&action_message(&id))),
        made: MadeSection::Ability(snipe),
    };
    assert_eq!(produced.import.actions[&id], expected);
    // Loaded as its sniper comes, where a special power's cast charges; pressed at a unit alone.
    assert!(!expected.keys.starts_cooling);
    let press = ScriptPress::Button("Command_Snipe".to_owned());
    assert_eq!(
        produced.import.script_press(&rules, &press).orders,
        [PressedOrder {
            unit_type: declared("sniper"),
            gives: ButtonGives::Action { action: id.clone() },
            takes: PressTakes::Unit,
            power: None,
        }]
    );
    let table = Toml::write(&produced.import.actions[&id].table());
    assert!(
        table.contains(
            "[on_resolve.capture]\nteam = \"neutral\"\n\n[[on_resolve]]\n\n\
             [on_resolve.modifier]\nid = \"unmanned\"\n"
        ),
        "{table}"
    );
    let crew = AbilityCast {
        targeting: Targeting::Unit(vec![filter("all:unmanned")]),
        range: ActionRange::meters(Num::int(10)),
        windup_ms: 0,
        reload_ms: 0,
        persists: None,
        effect: AbilityEffect::Crew {
            tag: declared("unmanned"),
        },
        withdraw: None,
        spending: Spending::Spent,
        kind: AbilityKind::Use,
    };
    let id = declared("crew");
    let expected = ImportedAction {
        keys: crew.keys(None, None),
        made: MadeSection::Ability(crew),
    };
    assert_eq!(produced.import.actions[&id], expected);
    let table = Toml::write(&produced.import.actions[&id].table());
    assert!(
        table.starts_with("kind = \"use\"\n") || table.contains("\nkind = \"use\"\n"),
        "{table}"
    );
    assert!(
        table.contains(
            "[on_resolve.capture]\n\n[[on_resolve]]\n\n[on_resolve.purge]\ntag = \"unmanned\"\n\n\
             [[on_resolve]]\nto = \"source\"\n\n[on_resolve.remove]\n"
        ),
        "{table}"
    );
    let used = |unit: &str| {
        let added = produced.stores.additions.get(&TypeName::named(unit));
        added.map_or_else(Vec::new, |added| added.uses.0.clone())
    };
    let crewed = UseData {
        action: id,
        users: filter("all:infantry"),
        open: Some(TagFilterData::new(filter("all:unmanned").tags)),
    };
    assert_eq!(used("tank"), [crewed]);
    assert_eq!(used("drone"), []);
    assert_eq!(used("sniper"), []);
    assert_eq!(
        produced.stores.modifiers.of("unmanned"),
        &ImportedModifier {
            tags: vec![declared("disabled"), declared("unmanned")],
            ..ImportedModifier::tagged(&declared("disabled"))
        }
    );
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Power(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(dropped, [("Command_Snipe", PowerDropCause::FireWeapon)]);
    for unit in ["grenadier", "gunner"] {
        let commands = produced.stores.additions.commands(&TypeName::named(unit));
        assert!(commands.is_empty(), "{unit}");
    }
    let blasted = |blast: &str| {
        let objects = format!("Object Tank\n KindOf = VEHICLE\nEnd\nObject Shell\n{blast}End\n");
        let rules = ZeroHourRules::of_objects(ObjectIni::of(&[&objects]));
        let mut names = ImportNames::default();
        let tank = rules.objects.named("Tank").unwrap();
        names.unit_type(tank, &rules).unwrap();
        let produced = Produced::of(&rules, names, Additions::default());
        let added = produced.stores.additions.get(&TypeName::named("tank"));
        let crewed = added.is_some_and(|added| !added.uses.0.is_empty());
        let mut modifiers = produced.stores.modifiers.iter();
        let modifier = modifiers.any(|(name, _)| name.as_str() == "unmanned");
        [crewed, modifier]
    };
    let blast = " Behavior = NeutronBlastBehavior M1\n End\n";
    assert_eq!(blasted(blast), [true, true]);
    assert_eq!(blasted(""), [false, false]);
}

#[test]
fn a_fire_at_a_point_is_a_cast_that_attacks_it_under_its_slots_lock_while_its_weapon_fires() {
    // A dragon's button fires its secondary flame, which no source chooses, at a point: a cast
    // anywhere, at once, whose resolve gives the dragon the point as its attack target under the
    // lock of its secondary slot, which it holds as a modifier of the lock's tag. Its upgraded
    // button needs its upgrade by its tag. A sprayer's weapon of the slot drops, of no delay
    // between its shots, so its button drops; so do one of a count of shots, and one of a slot no
    // weapon set fills (09-zero-hour.md, A fire at a point is an attack its button orders;
    // 09-zero-hour.md, A lock is a tag of a slot). A dozer's button of the set that clears mines
    // sweeps the point within its scoop's continue range, 100, scanning each frame, 33 ms; a
    // clearer's, of no clearing set, and a shovel's, of a weapon of no continue range, drop
    // (09-zero-hour.md, A clearing of mines is a sweep).
    const OBJECTS: &str = "\
        Object Dragon\n CommandSet = WallSet\n\
         WeaponSet\n  Conditions = None\n  Weapon = PRIMARY Flame\n  Weapon = SECONDARY Wall\n\
          AutoChooseSources = SECONDARY NONE\n End\nEnd\n\
        Object Sprayer\n CommandSet = WallSet\n\
         WeaponSet\n  Conditions = None\n  Weapon = PRIMARY Flame\n  Weapon = SECONDARY Spray\n\
          AutoChooseSources = SECONDARY NONE\n End\nEnd\n\
        Object Clearer\n CommandSet = ClearSet\n\
         WeaponSet\n  Conditions = None\n  Weapon = PRIMARY Flame\n  Weapon = SECONDARY Wall\n\
         End\nEnd\n\
        Object Counter\n CommandSet = CountSet\n\
         WeaponSet\n  Conditions = None\n  Weapon = PRIMARY Flame\n  Weapon = SECONDARY Wall\n\
         End\nEnd\n\
        Object Unfilled\n CommandSet = WallSet\n\
         WeaponSet\n  Conditions = None\n  Weapon = PRIMARY Flame\n End\nEnd\n\
        Object Dozer\n CommandSet = DozerSet\n\
         WeaponSet\n  Conditions = None\n  Weapon = PRIMARY None\n End\n\
         WeaponSet\n  Conditions = MINE_CLEARING_DETAIL\n  Weapon = PRIMARY Scoop\n End\nEnd\n\
        Object Shovel\n CommandSet = DozerSet\n\
         WeaponSet\n  Conditions = MINE_CLEARING_DETAIL\n  Weapon = PRIMARY Spade\n End\nEnd\n";
    const WEAPONS: &str = "\
        Weapon Flame\n PrimaryDamage = 5\n AttackRange = 100\n DelayBetweenShots = 100\nEnd\n\
        Weapon Wall\n PrimaryDamage = 10\n AttackRange = 25\n DelayBetweenShots = 40\nEnd\n\
        Weapon Spray\n PrimaryDamage = 10\n AttackRange = 25\nEnd\n\
        Weapon Scoop\n PrimaryDamage = 1\n AttackRange = 5\n DamageType = DISARM\n\
         AntiGround = No\n AntiMine = Yes\n ContinueAttackRange = 100\nEnd\n\
        Weapon Spade\n PrimaryDamage = 1\n AttackRange = 5\n DamageType = DISARM\n\
         AntiGround = No\n AntiMine = Yes\nEnd\n";
    const SETS: &str = "CommandSet WallSet\n 1 = Command_Wall\n 2 = Command_UpWall\nEnd\n\
        CommandSet ClearSet\n 1 = Command_Clear\nEnd\n\
        CommandSet CountSet\n 1 = Command_Count\nEnd\n\
        CommandSet DozerSet\n 1 = Command_Disarm\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Wall\n Command = FIRE_WEAPON\n WeaponSlot = SECONDARY\n\
         Options = NEED_TARGET_POS\nEnd\n\
        CommandButton Command_UpWall\n Command = FIRE_WEAPON\n WeaponSlot = SECONDARY\n\
         Options = NEED_TARGET_POS NEED_UPGRADE\n Upgrade = Upgrade_Wall\nEnd\n\
        CommandButton Command_Clear\n Command = FIRE_WEAPON\n WeaponSlot = SECONDARY\n\
         Options = NEED_TARGET_POS USES_MINE_CLEARING_WEAPONSET\nEnd\n\
        CommandButton Command_Count\n Command = FIRE_WEAPON\n WeaponSlot = SECONDARY\n\
         Options = NEED_TARGET_POS\n MaxShotsToFire = 1\nEnd\n\
        CommandButton Command_Disarm\n Command = FIRE_WEAPON\n WeaponSlot = PRIMARY\n\
         Options = NEED_TARGET_POS USES_MINE_CLEARING_WEAPONSET\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.weapons.read(WEAPONS.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for object in [
        "Dragon", "Sprayer", "Clearer", "Counter", "Unfilled", "Dozer", "Shovel",
    ] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let produced = Produced::of(&rules, names, Additions::default());
    let wall = AbilityCast {
        targeting: Targeting::Point,
        range: ActionRange::Global,
        windup_ms: 0,
        reload_ms: 0,
        persists: None,
        effect: AbilityEffect::Attack {
            modifier: declared("weapon_lock_secondary"),
        },
        withdraw: None,
        spending: Spending::Kept,
        kind: AbilityKind::Cast,
    };
    let id = declared("fire_secondary_dragon");
    let commands = produced
        .stores
        .additions
        .commands(&TypeName::named("dragon"));
    assert_eq!(commands, std::slice::from_ref(&id));
    let expected = ImportedAction {
        keys: wall.keys(None, Some(&action_message(&id))),
        made: MadeSection::Ability(wall.clone()),
    };
    assert_eq!(produced.import.actions[&id], expected);
    let table = Toml::write(&produced.import.actions[&id].table());
    let line = "[on_resolve.attack]\nmodifier = \"weapon_lock_secondary\"";
    assert!(table.contains(line), "{line} of {table}");
    assert_eq!(
        produced.stores.modifiers.of("weapon_lock_secondary"),
        &ImportedModifier::tagged(&declared("weapon_lock_secondary"))
    );
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Power(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Command_Clear", PowerDropCause::FireWeapon),
            ("Command_Count", PowerDropCause::FireWeapon),
            ("Command_Disarm", PowerDropCause::FireWeapon),
            ("Command_Wall", PowerDropCause::FireWeapon),
            ("Command_UpWall", PowerDropCause::FireWeapon),
        ]
    );
    let sweep = AbilityCast {
        effect: AbilityEffect::Sweep {
            reach: Num::int(100),
            scan_ms: 33,
        },
        ..wall
    };
    let id = declared("clear_mines_dozer");
    let commands = produced
        .stores
        .additions
        .commands(&TypeName::named("dozer"));
    assert_eq!(commands, std::slice::from_ref(&id));
    let expected = ImportedAction {
        keys: sweep.keys(None, Some(&action_message(&id))),
        made: MadeSection::Ability(sweep),
    };
    assert_eq!(produced.import.actions[&id], expected);
    let table = Toml::write(&produced.import.actions[&id].table());
    let line = "[[on_resolve]]\n\n[on_resolve.sweep]\nreach = \"100\"\nscan_ms = 33\n";
    assert!(table.contains(line), "{line} of {table}");
    for unit in ["sprayer", "clearer", "counter", "unfilled", "shovel"] {
        let commands = produced.stores.additions.commands(&TypeName::named(unit));
        assert!(commands.is_empty(), "{unit}");
    }
}

#[test]
fn a_power_of_a_marker_s_burst_is_a_cast_of_its_building_and_its_sciences_raise_its_heal() {
    // Emergency Repair: the center's power of `SCIENCE_Repair1`, ready again 240 s after a use,
    // makes a marker that heals vehicles by 100 within 100 m, 200 by `SCIENCE_Repair2`'s list and
    // 300 by `SCIENCE_Repair3`'s. Patch, a second power of `SCIENCE_Repair1`, makes the first
    // marker too. An outpost, which comes after the center, holds Emergency Repair of the second
    // marker alone, whose button drops, as the power is the center's lists. A power of a list
    // of two objects, and one of infantry, drop. A van's scan, of no science, needs an upgrade
    // and makes a ping of 150 m that holds 7.5 s and shrinks over 2.5 s: an area that sees, of
    // 8333 ms (`PingScan`), on the van's own timer, and starts paused, so it is cast only once
    // its unpause's tag holds too; a ping that shrinks to 50 m drops.
    const OBJECTS: &str = "\
        Object Center\n CommandSet = CenterSet\n\
         Behavior = OCLSpecialPower M1\n  SpecialPowerTemplate = Repair\n\
          UpgradeOCL = SCIENCE_Repair3 Heal3\n  UpgradeOCL = SCIENCE_Repair2 Heal2\n\
          OCL = Heal1\n  CreateLocation = CREATE_AT_LOCATION\n End\n\
         Behavior = OCLSpecialPower M2\n  SpecialPowerTemplate = Twice\n  OCL = Two\n\
          CreateLocation = CREATE_AT_LOCATION\n End\n\
         Behavior = OCLSpecialPower M3\n  SpecialPowerTemplate = Medic\n  OCL = Medic\n\
          CreateLocation = CREATE_AT_LOCATION\n End\n\
         Behavior = OCLSpecialPower M4\n  SpecialPowerTemplate = Patch\n  OCL = Heal1\n\
          CreateLocation = CREATE_AT_LOCATION\n End\nEnd\n\
        Object Outpost\n CommandSet = OutpostSet\n\
         Behavior = OCLSpecialPower M1\n  SpecialPowerTemplate = Repair\n  OCL = Heal2\n\
          CreateLocation = CREATE_AT_LOCATION\n End\nEnd\n\
        Object Van\n CommandSet = VanSet\n\
         Behavior = OCLSpecialPower M1\n  SpecialPowerTemplate = Scan\n  OCL = Ping\n\
          CreateLocation = CREATE_AT_LOCATION\n  StartsPaused = Yes\n End\n\
         Behavior = OCLSpecialPower M2\n  SpecialPowerTemplate = Far\n  OCL = Far\n\
          CreateLocation = CREATE_AT_LOCATION\n End\nEnd\n\
        Object Ping\n VisionRange = 150.0\n\
         Behavior = DynamicShroudClearingRangeUpdate M1\n  ShrinkDelay = 7500\n\
          ShrinkTime = 2500\n End\n\
         Behavior = DeletionUpdate M2\n  MinLifetime = 10000\n  MaxLifetime = 10000\n End\nEnd\n\
        Object Far\n VisionRange = 150.0\n\
         Behavior = DynamicShroudClearingRangeUpdate M1\n  FinalVision = 50\n End\nEnd\n\
        Object Marker1\n Behavior = AutoHealBehavior M1\n  HealingAmount = 100\n  Radius = 100.0\n\
          KindOf = VEHICLE\n  SingleBurst = Yes\n  StartsActive = Yes\n End\nEnd\n\
        Object Marker2\n Behavior = AutoHealBehavior M1\n  HealingAmount = 200\n  Radius = 100.0\n\
          KindOf = VEHICLE\n  SingleBurst = Yes\n  StartsActive = Yes\n End\nEnd\n\
        Object Marker3\n Behavior = AutoHealBehavior M1\n  HealingAmount = 300\n  Radius = 100.0\n\
          KindOf = VEHICLE\n  SingleBurst = Yes\n  StartsActive = Yes\n End\nEnd\n\
        Object Medic\n Behavior = AutoHealBehavior M1\n  HealingAmount = 50\n  Radius = 10.0\n\
          KindOf = INFANTRY\n  SingleBurst = Yes\n  StartsActive = Yes\n End\nEnd\n";
    const LISTS: &str = "\
        ObjectCreationList Heal1\n CreateObject\n  ObjectNames = Marker1\n  Count = 1\n End\nEnd\n\
        ObjectCreationList Heal2\n CreateObject\n  ObjectNames = Marker2\n  Count = 1\n End\nEnd\n\
        ObjectCreationList Heal3\n CreateObject\n  ObjectNames = Marker3\n  Count = 1\n End\nEnd\n\
        ObjectCreationList Two\n CreateObject\n  ObjectNames = Marker1 Marker2\n  Count = 1\n End\n\
         End\n\
        ObjectCreationList Medic\n CreateObject\n  ObjectNames = Medic\n  Count = 1\n End\nEnd\n\
        ObjectCreationList Ping\n CreateObject\n  ObjectNames = Ping\n  Count = 1\n End\nEnd\n\
        ObjectCreationList Far\n CreateObject\n  ObjectNames = Far\n  Count = 1\n End\nEnd\n";
    const POWERS: &str = "\
        SpecialPower Repair\n ReloadTime = 240000\n RequiredScience = SCIENCE_Repair1\n\
         SharedSyncedTimer = Yes\n PublicTimer = Yes\nEnd\n\
        SpecialPower Twice\n ReloadTime = 1000\n RequiredScience = SCIENCE_Repair1\nEnd\n\
        SpecialPower Medic\n ReloadTime = 1000\n RequiredScience = SCIENCE_Repair1\nEnd\n\
        SpecialPower Patch\n ReloadTime = 1000\n RequiredScience = SCIENCE_Repair1\nEnd\n\
        SpecialPower Scan\n ReloadTime = 30000\n PublicTimer = Yes\nEnd\n\
        SpecialPower Far\n ReloadTime = 30000\nEnd\n";
    const SETS: &str = "\
        CommandSet CenterSet\n 8 = Command_Repair\n 9 = Command_Twice\n 10 = Command_Medic\n\
         11 = Command_Patch\nEnd\n\
        CommandSet OutpostSet\n 8 = Command_Repair\nEnd\n\
        CommandSet VanSet\n 1 = Command_Scan\n 2 = Command_Far\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Repair\n Command = SPECIAL_POWER\n SpecialPower = Repair\nEnd\n\
        CommandButton Command_Twice\n Command = SPECIAL_POWER\n SpecialPower = Twice\nEnd\n\
        CommandButton Command_Medic\n Command = SPECIAL_POWER\n SpecialPower = Medic\nEnd\n\
        CommandButton Command_Patch\n Command = SPECIAL_POWER\n SpecialPower = Patch\nEnd\n\
        CommandButton Command_Scan\n Command = SPECIAL_POWER\n SpecialPower = Scan\n\
         Options = NEED_UPGRADE\n Upgrade = Upgrade_Scan\nEnd\n\
        CommandButton Command_Far\n Command = SPECIAL_POWER\n SpecialPower = Far\nEnd\n";
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]))
    };
    rules.creation_lists.read(LISTS.as_bytes()).unwrap();
    rules.powers.read(POWERS.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for producer in ["Center", "Outpost", "Van"] {
        let producer = rules.objects.named(producer).unwrap();
        names.unit_type(producer, &rules).unwrap();
    }
    let produced = Produced::of(&rules, names, Additions::default());
    let import = &produced.import;
    let declared = declared;
    let id = declared("power_repair");
    let patch = PowerNames::of("Patch").unwrap();
    assert_eq!(
        produced
            .stores
            .additions
            .commands(&TypeName::named("center")),
        [id.clone(), patch.id.clone()]
    );
    let heal = Stat::named("power_repair_heal").unwrap();
    let names = PowerNames::of("Repair").unwrap();
    assert_eq!((&names.id, &names.tag, &names.heal), (&id, &id, &heal));
    let cast = PowerCast::Heal {
        area: declared("marker1"),
        stat: heal.clone(),
    };
    let shared = PowerReload {
        reload_ms: 240_000,
        holder: CooldownHolder::Player,
        public: true,
    };
    let expected = ImportedAction {
        keys: cast.keys(Some(names.when()), shared, &text_id("action-power-repair")),
        made: MadeSection::Cast(cast),
    };
    assert_eq!(import.actions[&id], expected);
    // Its table: a point anywhere, its player's cooldown, its tag, and the heal of its area.
    let table = Toml::write(&import.actions[&id].table());
    for line in [
        "targeting = \"point\"",
        "range = \"global\"",
        "cooldown_ms = 240000",
        "cooldown_holder = \"player\"",
        "public = true",
        "when = \"all:power_repair\"",
        "[delivery]\narea = \"marker1\"",
        "[on_hit.heal.amount]\nparam = \"heal\"",
        "power_repair_heal = \"1\"",
    ] {
        assert!(table.contains(line), "{line} of {table}");
    }
    // Its player's timer starts ready and waits on no unit.
    for absent in ["starts_cooling", "cooldown_waits"] {
        assert!(!table.contains(absent), "{absent} of {table}");
    }
    // The first science's perk gives the tag and 100; each upgrade 100 more than the one below.
    // The perk of the science both powers name keeps what each gives: both tags, in the order
    // of their buttons, and both heals. The power is made once, of the center, and the outpost's
    // marker of 200 changes no heal.
    let added = |amount: i64| ImportedModifier::adding([(heal.clone(), Number::from(amount))]);
    let tagged = ImportedModifier {
        tags: vec![id, patch.id.clone()],
        ..ImportedModifier::adding([
            (heal.clone(), Number::from(100)),
            (patch.heal.clone(), Number::from(100)),
        ])
    };
    assert_eq!(
        import.powers.modifiers,
        BTreeMap::from([
            (declared("science_repair1"), tagged),
            (declared("science_repair2"), added(100)),
            (declared("science_repair3"), added(100)),
        ])
    );
    assert_eq!(import.powers.stats, BTreeSet::from([heal, patch.heal]));
    let areas: Vec<(&str, &AreaWrite)> = produced
        .stores
        .additions
        .iter()
        .filter_map(|(name, added)| Some((name.as_str(), added.area.as_ref()?)))
        .collect();
    let area = AreaWrite {
        radius: Num::int(100),
        delay_ms: 0,
        duration_ms: 0,
        affects: Some(AnyOf::from(FilterData::parse("allies:vehicle").unwrap())),
    };
    let ping = AreaWrite {
        radius: Num::int(150),
        delay_ms: 0,
        duration_ms: 8333,
        affects: None,
    };
    // The outpost's marker is no area, as its button dropped before it.
    assert_eq!(areas, [("marker1", &area), ("ping", &ping)]);
    // The scan: the van's own timer, while the van holds the tag of its upgrade and its unpause's,
    // and no heal.
    let scan = declared("power_scan");
    let van = TypeName::named("van");
    assert_eq!(
        produced.stores.additions.commands(&van),
        std::slice::from_ref(&scan)
    );
    let cast = PowerCast::Scan {
        area: declared("ping"),
    };
    let own = PowerReload {
        reload_ms: 30_000,
        holder: CooldownHolder::Unit,
        public: true,
    };
    let held =
        TagFilterData::new(
            ["upgrade_scan_held", "power_scan_unpause"].map(|name| FilterTag {
                name: declared(name),
                negated: false,
            }),
        );
    let expected = ImportedAction {
        keys: cast.keys(Some(held), own, &text_id("action-power-scan")),
        made: MadeSection::Cast(cast),
    };
    assert_eq!(import.actions[&scan], expected);
    let table = Toml::write(&import.actions[&scan].table());
    for line in [
        "cooldown_ms = 30000",
        "starts_cooling = true",
        "cooldown_waits = true",
        "public = true",
        "when = \"all:upgrade_scan_held:power_scan_unpause\"",
        "[delivery]\narea = \"ping\"",
    ] {
        assert!(table.contains(line), "{line} of {table}");
    }
    for absent in ["cooldown_holder", "on_hit", "params"] {
        assert!(!table.contains(absent), "{absent} of {table}");
    }
    let modifiers = &produced.stores.modifiers;
    let tag = "upgrade_scan_held";
    assert_eq!(modifiers.of(tag), &ImportedModifier::tagged(&declared(tag)));
    assert_eq!(modifiers.of("upgrade_scan"), &ImportedModifier::default());
    let outpost = produced
        .stores
        .additions
        .commands(&TypeName::named("outpost"));
    assert!(outpost.is_empty(), "{outpost:?}");
    let sciences = ["SCIENCE_Repair1", "SCIENCE_Repair2", "SCIENCE_Repair3"];
    assert!(
        sciences
            .iter()
            .all(|&science| import.sciences.contains(science))
    );
    // A list of two objects makes no one marker; a burst of infantry heals what no tag marks.
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Power(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Command_Twice", PowerDropCause::NoMarker),
            ("Command_Medic", PowerDropCause::Kind),
            ("Command_Repair", PowerDropCause::OtherLists),
            ("Command_Far", PowerDropCause::Scan),
        ]
    );
}

#[test]
fn a_power_of_a_marker_s_weapon_bonus_lands_its_level_s_area_of_a_timed_modifier() {
    // Frenzy: the center's power of `SCIENCE_Frenzy1` makes a marker whose one pulse, as it is
    // deleted before its next, gives its allies that may attack, but structures, `FRENZY_ONE`
    // within 200 m for 10 s; `SCIENCE_Frenzy2`'s and `SCIENCE_Frenzy3`'s lists, 20 s of
    // `FRENZY_TWO` and 30 s of `FRENZY_THREE`. `GameData.ini` raises damage by 25%, 50% and 100%
    // at the three levels. A marker that pulses again before it goes, and one of a horde's
    // condition, drop their buttons.
    const OBJECTS: &str = "\
        Object Center\n CommandSet = CenterSet\n\
         Behavior = OCLSpecialPower M1\n  SpecialPowerTemplate = Frenzy\n\
          UpgradeOCL = SCIENCE_Frenzy3 Frenzy3\n  UpgradeOCL = SCIENCE_Frenzy2 Frenzy2\n\
          OCL = Frenzy1\n  CreateLocation = CREATE_AT_LOCATION\n End\n\
         Behavior = OCLSpecialPower M2\n  SpecialPowerTemplate = Pulsing\n  OCL = Pulsing\n\
          CreateLocation = CREATE_AT_LOCATION\n End\n\
         Behavior = OCLSpecialPower M3\n  SpecialPowerTemplate = Horde\n  OCL = Horde\n\
          CreateLocation = CREATE_AT_LOCATION\n End\nEnd\n\
        Object Frenzy1\n Behavior = WeaponBonusUpdate M1\n  RequiredAffectKindOf = CAN_ATTACK\n\
          ForbiddenAffectKindOf = STRUCTURE\n  BonusDuration = 10000\n  BonusDelay = 100000\n\
          BonusRange = 200\n  BonusConditionType = FRENZY_ONE\n End\n\
         Behavior = DeletionUpdate M2\n  MinLifetime = 1\n  MaxLifetime = 1\n End\nEnd\n\
        Object Frenzy2\n Behavior = WeaponBonusUpdate M1\n  RequiredAffectKindOf = CAN_ATTACK\n\
          ForbiddenAffectKindOf = STRUCTURE\n  BonusDuration = 20000\n  BonusDelay = 100000\n\
          BonusRange = 200\n  BonusConditionType = FRENZY_TWO\n End\n\
         Behavior = DeletionUpdate M2\n  MinLifetime = 1\n  MaxLifetime = 1\n End\nEnd\n\
        Object Frenzy3\n Behavior = WeaponBonusUpdate M1\n  RequiredAffectKindOf = CAN_ATTACK\n\
          ForbiddenAffectKindOf = STRUCTURE\n  BonusDuration = 30000\n  BonusDelay = 100000\n\
          BonusRange = 200\n  BonusConditionType = FRENZY_THREE\n End\n\
         Behavior = DeletionUpdate M2\n  MinLifetime = 1\n  MaxLifetime = 1\n End\nEnd\n\
        Object Pulsing\n Behavior = WeaponBonusUpdate M1\n  BonusDuration = 10000\n\
          BonusDelay = 1000\n  BonusRange = 200\n  BonusConditionType = FRENZY_ONE\n End\n\
         Behavior = DeletionUpdate M2\n  MinLifetime = 5000\n  MaxLifetime = 5000\n End\nEnd\n\
        Object Horde\n Behavior = WeaponBonusUpdate M1\n  BonusDuration = 10000\n\
          BonusDelay = 100000\n  BonusRange = 200\n  BonusConditionType = HORDE\n End\n\
         Behavior = DeletionUpdate M2\n  MinLifetime = 1\n  MaxLifetime = 1\n End\nEnd\n";
    const LISTS: &str = "\
        ObjectCreationList Frenzy1\n CreateObject\n  ObjectNames = Frenzy1\n  Count = 1\n End\n\
         End\n\
        ObjectCreationList Frenzy2\n CreateObject\n  ObjectNames = Frenzy2\n  Count = 1\n End\n\
         End\n\
        ObjectCreationList Frenzy3\n CreateObject\n  ObjectNames = Frenzy3\n  Count = 1\n End\n\
         End\n\
        ObjectCreationList Pulsing\n CreateObject\n  ObjectNames = Pulsing\n  Count = 1\n End\n\
         End\n\
        ObjectCreationList Horde\n CreateObject\n  ObjectNames = Horde\n  Count = 1\n End\nEnd\n";
    const POWERS: &str = "\
        SpecialPower Frenzy\n ReloadTime = 240000\n RequiredScience = SCIENCE_Frenzy1\n\
         SharedSyncedTimer = Yes\nEnd\n\
        SpecialPower Pulsing\n ReloadTime = 1000\n RequiredScience = SCIENCE_Frenzy1\nEnd\n\
        SpecialPower Horde\n ReloadTime = 1000\n RequiredScience = SCIENCE_Frenzy1\nEnd\n";
    const SETS: &str = "CommandSet CenterSet\n 1 = Command_Frenzy\n 2 = Command_Pulsing\n\
         3 = Command_Horde\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Frenzy\n Command = SPECIAL_POWER\n SpecialPower = Frenzy\nEnd\n\
        CommandButton Command_Pulsing\n Command = SPECIAL_POWER\n SpecialPower = Pulsing\nEnd\n\
        CommandButton Command_Horde\n Command = SPECIAL_POWER\n SpecialPower = Horde\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.creation_lists.read(LISTS.as_bytes()).unwrap();
    rules.powers.read(POWERS.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    rules.game_data.frenzy_damage = [1.25, 1.5, 2.0];
    let mut names = ImportNames::default();
    let center = rules.objects.named("Center").unwrap();
    names.unit_type(center, &rules).unwrap();
    let produced = Produced::of(&rules, names, Additions::default());
    let import = &produced.import;
    let names = PowerNames::of("Frenzy").unwrap();
    let id = declared("power_frenzy");
    let center = TypeName::named("center");
    assert_eq!(
        produced.stores.additions.commands(&center),
        std::slice::from_ref(&id)
    );
    let landing = |level: u8, condition: &str, duration_ms| Landing {
        area: declared(&format!("frenzy{level}")),
        modifier: declared(condition),
        duration_ms: Some(duration_ms),
    };
    let level = |level: u8, condition: &str, duration_ms| PowerLevel {
        tag: declared(&format!("science_frenzy{level}")),
        then: landing(level, condition, duration_ms),
    };
    let cast = PowerCast::Landing(PowerLanding {
        own: landing(1, "frenzy_one", 10_000),
        levels: vec![
            level(3, "frenzy_three", 30_000),
            level(2, "frenzy_two", 20_000),
        ],
    });
    let reload = PowerReload {
        reload_ms: 240_000,
        holder: CooldownHolder::Player,
        public: false,
    };
    let expected = ImportedAction {
        keys: cast.keys(Some(names.when()), reload, &text_id("action-power-frenzy")),
        made: MadeSection::Cast(cast),
    };
    assert_eq!(import.actions[&id], expected);
    // Its table: the first case its caster's tags hold, the third level's before the second's,
    // then its own.
    let table = Toml::write(&import.actions[&id].table());
    let resolve = &table[table.find("[[on_resolve]]").unwrap()..];
    let order = [
        "[[on_resolve]]\nto = \"source\"",
        "when = \"all:science_frenzy3\"",
        "area = \"frenzy3\"",
        "duration_ms = 30000\nid = \"frenzy_three\"",
        "when = \"all:science_frenzy2\"",
        "area = \"frenzy2\"",
        "duration_ms = 20000\nid = \"frenzy_two\"",
        "area = \"frenzy1\"",
        "duration_ms = 10000\nid = \"frenzy_one\"",
    ];
    let mut from = 0;
    for line in order {
        let at = resolve[from..].find(line);
        let at = at.unwrap_or_else(|| panic!("{line} after {from} of {resolve}"));
        from += at + line.len();
    }
    assert!(table.contains("when = \"all:power_frenzy\""), "{table}");
    // Each marker an area of 200 m of its allies that may attack, but structures, at once.
    let area = AreaWrite {
        radius: Num::int(200),
        delay_ms: 0,
        duration_ms: 0,
        affects: Some(AnyOf::from(
            FilterData::parse("allies:can_attack:!structure").unwrap(),
        )),
    };
    let areas: Vec<(&str, &AreaWrite)> = produced
        .stores
        .additions
        .iter()
        .filter_map(|(name, added)| Some((name.as_str(), added.area.as_ref()?)))
        .collect();
    assert_eq!(
        areas,
        [("frenzy1", &area), ("frenzy2", &area), ("frenzy3", &area)]
    );
    // The first science's perk gives the power's tag, each level's its own; each condition's
    // modifier adds its damage past 1 to Frenzy's stat: 0.25, 0.5 and 1.
    let tagged = |tag: &str| ImportedModifier::tagged(&declared(tag));
    assert_eq!(
        import.powers.modifiers,
        BTreeMap::from([
            (declared("science_frenzy1"), tagged("power_frenzy")),
            (declared("science_frenzy2"), tagged("science_frenzy2")),
            (declared("science_frenzy3"), tagged("science_frenzy3")),
        ])
    );
    let frenzy = rules.names.frenzy_damage.clone();
    let modifiers = &produced.stores.modifiers;
    for (condition, added) in [
        ("frenzy_one", Num::QUARTER),
        ("frenzy_two", Num::HALF),
        ("frenzy_three", Num::ONE),
    ] {
        let expected = ImportedModifier::adding([(frenzy.clone(), Number::from(added))]);
        assert_eq!(modifiers.of(condition), &expected, "{condition}");
    }
    // A marker that pulses again finds no marker; a horde's condition no frenzy's stat. The
    // power that lands is short of what the original reaches.
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Power(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Command_Frenzy", PowerDropCause::BonusReach),
            ("Command_Pulsing", PowerDropCause::NoMarker),
            ("Command_Horde", PowerDropCause::Bonus),
        ]
    );
}

#[test]
fn a_power_of_a_marker_s_stealth_grant_lands_an_area_of_a_modifier_of_no_end() {
    // The GPS Scrambler: the center's power of `SCIENCE_GPSScrambler` makes a marker that grants
    // its allies' vehicles and infantry a stealth within its final 100 m, for good. A grant of a
    // kind the import does not read, and one of levels, drop their buttons.
    const OBJECTS: &str = "\
        Object Center\n CommandSet = CenterSet\n\
         Behavior = OCLSpecialPower M1\n  SpecialPowerTemplate = Scrambler\n  OCL = Scrambler\n\
          CreateLocation = CREATE_AT_LOCATION\n End\n\
         Behavior = OCLSpecialPower M2\n  SpecialPowerTemplate = Odd\n  OCL = Odd\n\
          CreateLocation = CREATE_AT_LOCATION\n End\n\
         Behavior = OCLSpecialPower M3\n  SpecialPowerTemplate = Leveled\n  OCL = Scrambler\n\
          UpgradeOCL = SCIENCE_Two Scrambler\n  CreateLocation = CREATE_AT_LOCATION\n End\nEnd\n\
        Object Scrambler\n Behavior = GrantStealthBehavior M1\n  StartRadius = 20.0\n\
          FinalRadius = 100.0\n  RadiusGrowRate = 10.0\n  KindOf = VEHICLE INFANTRY\n End\nEnd\n\
        Object Odd\n Behavior = GrantStealthBehavior M1\n  FinalRadius = 100.0\n\
          KindOf = INFANTRY BLAST_CRATER\n End\nEnd\n";
    const LISTS: &str = "\
        ObjectCreationList Scrambler\n CreateObject\n  ObjectNames = Scrambler\n  Count = 1\n End\n\
         End\n\
        ObjectCreationList Odd\n CreateObject\n  ObjectNames = Odd\n  Count = 1\n End\nEnd\n";
    const POWERS: &str = "\
        SpecialPower Scrambler\n ReloadTime = 240000\n RequiredScience = SCIENCE_GPSScrambler\n\
         SharedSyncedTimer = Yes\nEnd\n\
        SpecialPower Odd\n ReloadTime = 1000\n RequiredScience = SCIENCE_GPSScrambler\nEnd\n\
        SpecialPower Leveled\n ReloadTime = 1000\n RequiredScience = SCIENCE_GPSScrambler\nEnd\n";
    const SETS: &str = "CommandSet CenterSet\n 1 = Command_Scrambler\n 2 = Command_Odd\n\
         3 = Command_Leveled\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Scrambler\n Command = SPECIAL_POWER\n SpecialPower = Scrambler\nEnd\n\
        CommandButton Command_Odd\n Command = SPECIAL_POWER\n SpecialPower = Odd\nEnd\n\
        CommandButton Command_Leveled\n Command = SPECIAL_POWER\n SpecialPower = Leveled\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.creation_lists.read(LISTS.as_bytes()).unwrap();
    rules.powers.read(POWERS.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    let center = rules.objects.named("Center").unwrap();
    names.unit_type(center, &rules).unwrap();
    let produced = Produced::of(&rules, names, Additions::default());
    let import = &produced.import;
    let names = PowerNames::of("Scrambler").unwrap();
    let id = declared("power_scrambler");
    assert_eq!(
        produced
            .stores
            .additions
            .commands(&TypeName::named("center")),
        std::slice::from_ref(&id)
    );
    let cast = PowerCast::Landing(PowerLanding {
        own: Landing {
            area: declared("scrambler"),
            modifier: declared("stealth_granted"),
            duration_ms: None,
        },
        levels: Vec::new(),
    });
    let reload = PowerReload {
        reload_ms: 240_000,
        holder: CooldownHolder::Player,
        public: false,
    };
    let expected = ImportedAction {
        keys: cast.keys(
            Some(names.when()),
            reload,
            &text_id("action-power-scrambler"),
        ),
        made: MadeSection::Cast(cast),
    };
    assert_eq!(import.actions[&id], expected);
    // Its one landing, its modifier of no time.
    let table = Toml::write(&import.actions[&id].table());
    let resolve = &table[table.find("[[on_resolve]]").unwrap()..];
    assert!(!resolve.contains("duration_ms"), "{resolve}");
    assert!(!resolve.contains("first"), "{resolve}");
    assert!(resolve.contains("id = \"stealth_granted\""), "{resolve}");
    // The marker an area of 100 m, its final radius, of its allies' vehicles or infantry, at
    // once.
    let affects =
        ["allies:infantry", "allies:vehicle"].map(|text| FilterData::parse(text).unwrap());
    let area = AreaWrite {
        radius: Num::int(100),
        delay_ms: 0,
        duration_ms: 0,
        affects: AnyOf::new(affects.into()),
    };
    let areas: Vec<(&str, &AreaWrite)> = produced
        .stores
        .additions
        .iter()
        .filter_map(|(name, added)| Some((name.as_str(), added.area.as_ref()?)))
        .collect();
    assert_eq!(areas, [("scrambler", &area)]);
    // The science's perk gives the power's tag; the grant's modifier, the tag of its name.
    assert_eq!(
        import.powers.modifiers,
        BTreeMap::from([(
            declared("science_gpsscrambler"),
            ImportedModifier::tagged(&declared("power_scrambler"))
        )])
    );
    let granted = ImportedModifier::tagged(&rules.names.stealth_granted);
    assert_eq!(produced.stores.modifiers.of("stealth_granted"), &granted);
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Power(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Command_Scrambler", PowerDropCause::GrantReach),
            ("Command_Odd", PowerDropCause::Grant),
            ("Command_Leveled", PowerDropCause::NoMarker),
        ]
    );
}

#[test]
fn a_cash_hack_is_a_steal_of_its_level_and_a_bounty_an_upgrade_of_its_center() {
    // China's Cash Hack takes 1000, or 4000 of a player of `SCIENCE_Hack3`, first, else 2000 of
    // one of `SCIENCE_Hack2`; a hack below 0 drops, and another producer's of other amounts.
    // GLA's 5 % bounty raises the share of a player of `SCIENCE_Bounty1` at each center; one of
    // 150 % drops, and one of no science raises nothing, as no player holds it.
    const OBJECTS: &str = "\
        Object Center\n CommandSet = CenterSet\n\
         Behavior = CashHackSpecialPower M1\n  SpecialPowerTemplate = Hack\n\
          UpgradeMoneyAmount = SCIENCE_Hack3 4000\n  UpgradeMoneyAmount = SCIENCE_Hack2 2000\n\
          MoneyAmount = 1000\n End\n\
         Behavior = CashHackSpecialPower M2\n  SpecialPowerTemplate = Negative\n\
          MoneyAmount = -5\n End\n\
         Behavior = CashBountyPower M3\n  SpecialPowerTemplate = Bounty1\n  Bounty = 5%\n End\n\
         Behavior = CashBountyPower M4\n  SpecialPowerTemplate = Bounty2\n  Bounty = 150%\n\
          End\n\
         Behavior = CashBountyPower M5\n  SpecialPowerTemplate = Unlearned\n  Bounty = 10%\n\
          End\nEnd\n\
        Object Other\n CommandSet = OtherSet\n\
         Behavior = CashHackSpecialPower M1\n  SpecialPowerTemplate = Hack\n\
          MoneyAmount = 500\n End\n\
         Behavior = CashBountyPower M2\n  SpecialPowerTemplate = Bounty1\n  Bounty = 5%\n End\n\
        End\n";
    const POWERS: &str = "\
        SpecialPower Hack\n ReloadTime = 240000\n RequiredScience = SCIENCE_Hack1\n\
         SharedSyncedTimer = Yes\nEnd\n\
        SpecialPower Negative\n ReloadTime = 1000\n RequiredScience = SCIENCE_Hack1\nEnd\n\
        SpecialPower Bounty1\n RequiredScience = SCIENCE_Bounty1\nEnd\n\
        SpecialPower Bounty2\n RequiredScience = SCIENCE_Bounty2\nEnd\n\
        SpecialPower Unlearned\nEnd\n";
    const SETS: &str = "CommandSet CenterSet\n 1 = Command_Hack\n 2 = Command_Negative\nEnd\n\
        CommandSet OtherSet\n 1 = Command_Hack\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Hack\n Command = SPECIAL_POWER\n SpecialPower = Hack\nEnd\n\
        CommandButton Command_Negative\n Command = SPECIAL_POWER\n SpecialPower = Negative\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.powers.read(POWERS.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for object in ["Center", "Other"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let produced = Produced::of(&rules, names, Additions::default());
    let import = &produced.import;
    let names = PowerNames::of("Hack").unwrap();
    let id = declared("power_hack");
    let cast = PowerCast::Steal {
        targets: rules.names.cash_hacked.clone(),
        steal: PowerSteal {
            resource: rules.names.money.clone(),
            own: 1000,
            levels: vec![
                PowerLevel {
                    tag: declared("science_hack3"),
                    then: 4000,
                },
                PowerLevel {
                    tag: declared("science_hack2"),
                    then: 2000,
                },
            ],
        },
    };
    let reload = PowerReload {
        reload_ms: 240_000,
        holder: CooldownHolder::Player,
        public: false,
    };
    let keys = cast.keys(Some(names.when()), reload, &text_id("action-power-hack"));
    assert_eq!(
        keys.targeting,
        Targeting::Unit(vec![
            FilterData::parse("enemies:structure:cash_generator:capturable:!constructing").unwrap()
        ])
    );
    let expected = ImportedAction {
        keys,
        made: MadeSection::Cast(cast),
    };
    assert_eq!(import.actions[&id], expected);
    // The first case its caster's tags hold, in the module's order, each a steal at the target.
    let table = Toml::write(&import.actions[&id].table());
    let resolve = &table[table.find("[[on_resolve]]").unwrap()..];
    assert_eq!(resolve, STEAL_LEVELS, "{resolve}");
    // The other producer's hack, of other amounts, drops.
    let commands = |name: &str| produced.added(&TypeName::named(name)).commands;
    assert_eq!(commands("center"), std::slice::from_ref(&id));
    assert!(commands("other").is_empty());
    // The first science's perk gives the power's tag, each upgrade's its own.
    assert_eq!(
        import.powers.modifiers,
        BTreeMap::from([
            (
                declared("science_hack1"),
                ImportedModifier::tagged(&declared("power_hack"))
            ),
            (
                declared("science_hack2"),
                ImportedModifier::tagged(&declared("science_hack2"))
            ),
            (
                declared("science_hack3"),
                ImportedModifier::tagged(&declared("science_hack3"))
            ),
        ])
    );
    // Each center's bounty an entry of the perk of its science, whose modifier's start raises
    // its player's share to 0.05, the decimal 5 % writes, one action and modifier of both.
    let bounty = declared("bounty_bounty1");
    let entry = UpgradeData {
        triggers: vec![declared("science_bounty1")],
        all: false,
        sources: NonZeroU32::MIN,
        conflicts: Vec::new(),
        when: None,
        below: None,
        stays: false,
        modifier: bounty.clone(),
    };
    for center in ["center", "other"] {
        let added = produced.added(&TypeName::named(center));
        assert_eq!(
            added.upgrades.unwrap().0,
            std::slice::from_ref(&entry),
            "{center}"
        );
    }
    let started = ImportedModifier {
        start_action: Some(bounty.clone()),
        ..ImportedModifier::default()
    };
    assert_eq!(produced.stores.modifiers.of("bounty_bounty1"), &started);
    let raise = ImportedAction {
        keys: ActionKeys::new(Targeting::Unit(vec![FilterData::all()])),
        made: MadeSection::Bounty(CashBounty {
            share: "0.05".parse().unwrap(),
        }),
    };
    assert_eq!(import.actions[&bounty], raise);
    let table = Toml::write(&raise.table());
    let resolve = &table[table.find("[[on_resolve]]").unwrap()..];
    assert_eq!(
        resolve,
        "[[on_resolve]]\n\n[on_resolve.bounty_share]\nshare = \"0.05\"\n"
    );
    assert_eq!(
        import.sciences,
        [
            "SCIENCE_Bounty1",
            "SCIENCE_Hack1",
            "SCIENCE_Hack2",
            "SCIENCE_Hack3"
        ]
        .map(str::to_owned)
        .into()
    );
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Power(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Command_Negative", PowerDropCause::CashHack),
            ("Bounty2", PowerDropCause::Bounty),
            ("Command_Hack", PowerDropCause::OtherLists),
        ]
    );
}

#[test]
fn a_spy_power_gives_its_caster_the_tag_of_its_spy_for_its_base_time() {
    // America's intelligence: the center's power gives it `spy_spy` for 30 s, by which
    // its type spies on every hostile unit while not disabled. Another producer's of another time
    // drops, and so does a producer of no sight, one of a contain, whose riders would add their
    // bonus, and one of no `SpyVisionUpdate` to turn on.
    const OBJECTS: &str = "\
        Object Center\n VisionRange = 200\n CommandSet = CenterSet\n\
         Behavior = SpyVisionSpecialPower M1\n  SpecialPowerTemplate = Spy\n\
          BaseDuration = 30000\n  BonusDurationPerCaptured = 10000\n End\n\
         Behavior = SpyVisionUpdate S\n End\nEnd\n\
        Object Other\n VisionRange = 200\n CommandSet = OtherSet\n\
         Behavior = SpyVisionSpecialPower M1\n  SpecialPowerTemplate = Spy\n\
          BaseDuration = 20000\n End\n\
         Behavior = SpyVisionUpdate S\n End\nEnd\n\
        Object Blind\n CommandSet = BlindSet\n\
         Behavior = SpyVisionSpecialPower M1\n  SpecialPowerTemplate = Blind\n End\n\
         Behavior = SpyVisionUpdate S\n End\nEnd\n\
        Object Bunker\n VisionRange = 200\n CommandSet = BunkerSet\n\
         Behavior = TransportContain C\n  Slots = 5\n End\n\
         Behavior = SpyVisionSpecialPower M1\n  SpecialPowerTemplate = Riders\n\
          BonusDurationPerCaptured = 10000\n End\n\
         Behavior = SpyVisionUpdate S\n End\nEnd\n\
        Object Lonely\n VisionRange = 200\n CommandSet = LonelySet\n\
         Behavior = SpyVisionSpecialPower M1\n  SpecialPowerTemplate = Lonely\n End\nEnd\n";
    const POWERS: &str = "\
        SpecialPower Spy\n ReloadTime = 300000\nEnd\n\
        SpecialPower Blind\nEnd\nSpecialPower Riders\nEnd\nSpecialPower Lonely\nEnd\n";
    const SETS: &str = "CommandSet CenterSet\n 1 = Command_Spy\nEnd\n\
        CommandSet OtherSet\n 1 = Command_Spy\nEnd\n\
        CommandSet BlindSet\n 1 = Command_Blind\nEnd\n\
        CommandSet BunkerSet\n 1 = Command_Riders\nEnd\n\
        CommandSet LonelySet\n 1 = Command_Lonely\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Spy\n Command = SPECIAL_POWER\n SpecialPower = Spy\nEnd\n\
        CommandButton Command_Blind\n Command = SPECIAL_POWER\n SpecialPower = Blind\nEnd\n\
        CommandButton Command_Riders\n Command = SPECIAL_POWER\n SpecialPower = Riders\nEnd\n\
        CommandButton Command_Lonely\n Command = SPECIAL_POWER\n SpecialPower = Lonely\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.powers.read(POWERS.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for object in ["Center", "Other", "Blind", "Bunker", "Lonely"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let produced = Produced::of(&rules, names, Additions::default());
    let import = &produced.import;
    let id = declared("power_spy");
    let spy = declared("spy_spy");
    let cast = PowerCast::Spy {
        modifier: spy.clone(),
    };
    let reload = PowerReload {
        reload_ms: 300_000,
        holder: CooldownHolder::Unit,
        public: false,
    };
    let keys = cast.keys(None, reload, &text_id("action-power-spy"));
    assert_eq!(keys.targeting, Targeting::None);
    let expected = ImportedAction {
        keys,
        made: MadeSection::Cast(cast),
    };
    assert_eq!(import.actions[&id], expected);
    let table = Toml::write(&import.actions[&id].table());
    let resolve = &table[table.find("[[on_resolve]]").unwrap()..];
    assert_eq!(
        resolve,
        "[[on_resolve]]\nto = \"source\"\n\n[on_resolve.modifier]\nid = \"spy_spy\"\n"
    );
    assert_eq!(
        produced.stores.modifiers.of("spy_spy"),
        &ImportedModifier {
            duration_ms: Some(Number::from(30_000)),
            ..ImportedModifier::tagged(&spy)
        }
    );
    let spying = SpyData {
        on: FilterData::parse("hostiles").unwrap(),
        requires: TagFilterData::new([
            FilterTag {
                name: spy,
                negated: false,
            },
            FilterTag {
                name: rules.names.disabled.clone(),
                negated: true,
            },
        ]),
    };
    let added = |name: &str| produced.added(&TypeName::named(name));
    assert_eq!(added("center").spies, [spying]);
    assert_eq!(added("center").commands, std::slice::from_ref(&id));
    for dropped in ["other", "blind", "bunker", "lonely"] {
        assert!(added(dropped).spies.is_empty(), "{dropped}");
        assert!(added(dropped).commands.is_empty(), "{dropped}");
    }
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Power(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Command_Blind", PowerDropCause::SpyVision),
            ("Command_Riders", PowerDropCause::SpyVision),
            ("Command_Lonely", PowerDropCause::SpyVision),
            ("Command_Spy", PowerDropCause::OtherLists),
        ]
    );
}

#[test]
fn a_cleanups_area_power_sweeps_its_point_past_its_scan() {
    // The ambulance's area cleanup sweeps the point its player aims at, as far as its scan's 100
    // and the module's 300 past it, each second its scan's rate, 30 frames (09-zero-hour.md, An
    // ambulance cleans what its scan finds). Another producer's of another reach drops, and so
    // does one of no `CleanupHazardUpdate`.
    const OBJECTS: &str = "\
        Object Ambulance\n CommandSet = AmbulanceSet\n\
         Behavior = CleanupHazardUpdate M0\n  ScanRate = 1000\n  ScanRange = 100\n End\n\
         Behavior = CleanupAreaPower M1\n  SpecialPowerTemplate = Cleanup\n\
          MaxMoveDistanceFromLocation = 300\n End\nEnd\n\
        Object Tech\n CommandSet = TechSet\n\
         Behavior = CleanupHazardUpdate M0\n  ScanRate = 1000\n  ScanRange = 100\n End\n\
         Behavior = CleanupAreaPower M1\n  SpecialPowerTemplate = Cleanup\n\
          MaxMoveDistanceFromLocation = 200\n End\nEnd\n\
        Object Truck\n CommandSet = TruckSet\n\
         Behavior = CleanupAreaPower M1\n  SpecialPowerTemplate = Dry\n End\nEnd\n";
    const POWERS: &str = "SpecialPower Cleanup\nEnd\nSpecialPower Dry\nEnd\n";
    const SETS: &str = "CommandSet AmbulanceSet\n 1 = Command_Cleanup\nEnd\n\
        CommandSet TechSet\n 1 = Command_Cleanup\nEnd\n\
        CommandSet TruckSet\n 1 = Command_Dry\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Cleanup\n Command = SPECIAL_POWER\n SpecialPower = Cleanup\nEnd\n\
        CommandButton Command_Dry\n Command = SPECIAL_POWER\n SpecialPower = Dry\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.powers.read(POWERS.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for object in ["Ambulance", "Tech", "Truck"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let produced = Produced::of(&rules, names, Additions::default());
    let id = declared("power_cleanup");
    let action = &produced.import.actions[&id];
    assert_eq!(action.keys.targeting, Targeting::Point);
    let table = Toml::write(&action.table());
    let resolve = &table[table.find("[[on_resolve]]").unwrap()..];
    assert_eq!(
        resolve,
        "[[on_resolve]]\n\n[on_resolve.sweep]\nreach = \"400\"\nscan_ms = 1000\n"
    );
    let added = |name: &str| produced.added(&TypeName::named(name));
    assert_eq!(added("ambulance").commands, std::slice::from_ref(&id));
    for dropped in ["tech", "truck"] {
        assert!(added(dropped).commands.is_empty(), "{dropped}");
    }
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Power(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Command_Cleanup", PowerDropCause::OtherLists),
            ("Command_Dry", PowerDropCause::CleanupArea),
        ]
    );
}

/// The `on_resolve` of a cash hack of two levels, as `power_level::on_resolve` writes it.
const STEAL_LEVELS: &str = "\
    [[on_resolve]]\nto = \"source\"\n\n\
    [[on_resolve.first]]\nwhen = \"all:science_hack3\"\n\n[[on_resolve.first.then]]\n\n\
    [on_resolve.first.then.steal]\namount = 4000\nname = \"money\"\n\n\
    [[on_resolve.first]]\nwhen = \"all:science_hack2\"\n\n[[on_resolve.first.then]]\n\n\
    [on_resolve.first.then.steal]\namount = 2000\nname = \"money\"\n\n\
    [[on_resolve.first]]\n\n[[on_resolve.first.then]]\n\n\
    [on_resolve.first.then.steal]\namount = 1000\nname = \"money\"\n";

#[test]
fn a_power_of_a_list_of_units_spawns_its_level_s_count_at_its_aim() {
    // The Rebel Ambush: the center's power of `SCIENCE_Ambush1` makes 4 rebels spread from 20 to
    // 30 out to 400 of the aim, fading in and dying on bad land; `SCIENCE_Ambush2`'s and
    // `SCIENCE_Ambush3`'s lists 8 and 16. The drone's power makes one drone above its aim, a unit
    // though it clears the shroud as a ping's marker does, as it moves. A list
    // of two objects, one of a count of 0, and levels of another object drop their buttons.
    const OBJECTS: &str = "\
        Object Center\n CommandSet = CenterSet\n\
         Behavior = OCLSpecialPower M1\n  SpecialPowerTemplate = Ambush\n\
          UpgradeOCL = SCIENCE_Ambush3 Ambush3\n  UpgradeOCL = SCIENCE_Ambush2 Ambush2\n\
          OCL = Ambush1\n  CreateLocation = CREATE_AT_LOCATION\n\
          OCLAdjustPositionToPassable = Yes\n End\n\
         Behavior = OCLSpecialPower M2\n  SpecialPowerTemplate = Drone\n  OCL = Drone\n\
          CreateLocation = CREATE_ABOVE_LOCATION\n End\n\
         Behavior = OCLSpecialPower M3\n  SpecialPowerTemplate = Pair\n  OCL = Pair\n\
          CreateLocation = CREATE_AT_LOCATION\n End\n\
         Behavior = OCLSpecialPower M4\n  SpecialPowerTemplate = Nobody\n  OCL = Nobody\n\
          CreateLocation = CREATE_AT_LOCATION\n End\n\
         Behavior = OCLSpecialPower M5\n  SpecialPowerTemplate = Mixed\n  OCL = Drone\n\
          UpgradeOCL = SCIENCE_Ambush2 Ambush2\n  CreateLocation = CREATE_AT_LOCATION\n End\n\
        End\n\
        Object Demo\n CommandSet = DemoSet\n\
         Behavior = OCLSpecialPower M1\n  SpecialPowerTemplate = Ambush\n  OCL = DemoAmbush\n\
          CreateLocation = CREATE_AT_LOCATION\n End\n\
        End\n\
        Object Rebel\n Locomotor = SET_NORMAL TankTreads\nEnd\n\
        Object DemoRebel\n Locomotor = SET_NORMAL TankTreads\nEnd\n\
        Object SpyDrone\n Locomotor = SET_NORMAL JetWings\n\
         Behavior = DynamicShroudClearingRangeUpdate M1\n  FinalVision = 50\n End\nEnd\n";
    const SPREAD: &str = "  SpreadFormation = Yes\n  MinDistanceAFormation = 20.0\n\
        MinDistanceBFormation = 30.0\n  MaxDistanceFormation = 400.0\n  FadeIn = Yes\n\
        DiesOnBadLand = Yes\n";
    const POWERS: &str = "\
        SpecialPower Ambush\n ReloadTime = 240000\n RequiredScience = SCIENCE_Ambush1\n\
         SharedSyncedTimer = Yes\nEnd\n\
        SpecialPower Drone\n ReloadTime = 90000\n RequiredScience = SCIENCE_Drone\n\
         SharedSyncedTimer = Yes\nEnd\n\
        SpecialPower Pair\n ReloadTime = 1000\n RequiredScience = SCIENCE_Drone\nEnd\n\
        SpecialPower Nobody\n ReloadTime = 1000\n RequiredScience = SCIENCE_Drone\nEnd\n\
        SpecialPower Mixed\n ReloadTime = 1000\n RequiredScience = SCIENCE_Drone\nEnd\n";
    const SETS: &str = "CommandSet CenterSet\n 1 = Command_Ambush\n 2 = Command_Drone\n\
         3 = Command_Pair\n 4 = Command_Nobody\n 5 = Command_Mixed\nEnd\n\
         CommandSet DemoSet\n 1 = Command_Ambush\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Ambush\n Command = SPECIAL_POWER\n SpecialPower = Ambush\nEnd\n\
        CommandButton Command_Drone\n Command = SPECIAL_POWER\n SpecialPower = Drone\nEnd\n\
        CommandButton Command_Pair\n Command = SPECIAL_POWER\n SpecialPower = Pair\nEnd\n\
        CommandButton Command_Nobody\n Command = SPECIAL_POWER\n SpecialPower = Nobody\nEnd\n\
        CommandButton Command_Mixed\n Command = SPECIAL_POWER\n SpecialPower = Mixed\nEnd\n";
    let lists = format!(
        "ObjectCreationList Ambush1\n CreateObject\n  ObjectNames = Rebel\n  Count = 4\n{SPREAD} End\nEnd\n\
         ObjectCreationList Ambush2\n CreateObject\n  ObjectNames = Rebel\n  Count = 8\n{SPREAD} End\nEnd\n\
         ObjectCreationList Ambush3\n CreateObject\n  ObjectNames = Rebel\n  Count = 16\n{SPREAD} End\nEnd\n\
         ObjectCreationList Drone\n CreateObject\n  ObjectNames = SpyDrone\n\
          Disposition = LIKE_EXISTING\n  Count = 1\n End\nEnd\n\
         ObjectCreationList Pair\n CreateObject\n  ObjectNames = Rebel SpyDrone\n End\nEnd\n\
         ObjectCreationList Nobody\n CreateObject\n  ObjectNames = Rebel\n  Count = 0\n End\nEnd\n\
         ObjectCreationList DemoAmbush\n CreateObject\n  ObjectNames = DemoRebel\n  Count = 2\n End\nEnd\n"
    );
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    rules.creation_lists.read(lists.as_bytes()).unwrap();
    rules.powers.read(POWERS.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for producer in ["Center", "Demo"] {
        let producer = rules.objects.named(producer).unwrap();
        names.unit_type(producer, &rules).unwrap();
    }
    let produced = Produced::of(&rules, names, Additions::default());
    let import = &produced.import;
    let [ambush, drone] = [declared("power_ambush"), declared("power_drone")];
    // A script fires the power, or presses its button, of either object at a point, at once, its
    // cooldown its player's; a power that dropped its button is none's.
    let pressed = ["center", "demo"].map(|unit_type| PressedOrder {
        unit_type: declared(unit_type),
        gives: ButtonGives::Action {
            action: produced
                .stores
                .additions
                .commands(&TypeName::named(unit_type))[0]
                .clone(),
        },
        takes: PressTakes::Point,
        power: Some(PressedPower {
            at_once: true,
            own: false,
        }),
    });
    for press in [
        ScriptPress::Power("Ambush".to_owned()),
        ScriptPress::Button("Command_Ambush".to_owned()),
    ] {
        assert_eq!(
            import.script_press(&rules, &press).orders,
            pressed,
            "{press:?}"
        );
    }
    let pair = ScriptPress::Power("Pair".to_owned());
    assert_eq!(import.script_press(&rules, &pair), PressedOrders::default());
    assert_eq!(
        produced
            .stores
            .additions
            .commands(&TypeName::named("center")),
        [ambush.clone(), drone.clone()]
    );
    // The rebels scatter from 20 to 30 out to 400 of the aim, by `findPositionAround`'s gap of
    // 5, each on open ground within `MAX_ADJUST_RADIUS`, 500, as the power moves its aim to
    // passable ground; the level's count is the first case its caster's tags hold, then its own 4.
    let scatter = SpawnScatter {
        near: [Num::int(20), Num::int(30)],
        far: Num::int(400),
        gap: Num::int(5),
    };
    let rebels = |count: u16| SpawnedUnits {
        unit_type: declared("rebel"),
        shape: SpawnShape {
            count: NonZeroU16::new(count).unwrap(),
            scatter: Some(scatter),
        },
    };
    let level = |level: u8, count| PowerLevel {
        tag: declared(&format!("science_ambush{level}")),
        then: rebels(count),
    };
    let cast = PowerCast::Spawn(PowerSpawn {
        own: rebels(4),
        levels: vec![level(3, 16), level(2, 8)],
        open_within: Some(Num::int(500)),
    });
    let reload = |reload_ms| PowerReload {
        reload_ms,
        holder: CooldownHolder::Player,
        public: false,
    };
    let names = PowerNames::of("Ambush").unwrap();
    let expected = ImportedAction {
        keys: cast.keys(
            Some(names.when()),
            reload(240_000),
            &text_id("action-power-ambush"),
        ),
        made: MadeSection::Cast(cast),
    };
    assert_eq!(import.actions[&ambush], expected);
    let table = Toml::write(&import.actions[&ambush].table());
    let resolve = &table[table.find("[[on_resolve]]").unwrap()..];
    let order = [
        "when = \"all:science_ambush3\"",
        "count = 16",
        "when = \"all:science_ambush2\"",
        "count = 8",
        "count = 4",
    ];
    let mut from = 0;
    for line in order {
        let at = resolve[from..].find(line);
        let at = at.unwrap_or_else(|| panic!("{line} after {from} of {resolve}"));
        from += at + line.len();
    }
    assert!(resolve.contains(r#"near = ["20", "30"]"#), "{resolve}");
    assert_eq!(
        resolve.matches(r#"open_within = "500""#).count(),
        3,
        "{resolve}"
    );
    // The demolitions center's own lists, of 2 of its own Rebels at the aim, are a cast of their
    // own, `power_ambush_2`, whose player keeps its cooldown under the first's.
    let demo_ambush = declared("power_ambush_2");
    assert_eq!(
        produced.stores.additions.commands(&TypeName::named("demo")),
        std::slice::from_ref(&demo_ambush)
    );
    let cast = PowerCast::Spawn(PowerSpawn {
        own: SpawnedUnits {
            unit_type: declared("demorebel"),
            shape: SpawnShape {
                count: NonZeroU16::new(2).unwrap(),
                scatter: None,
            },
        },
        levels: Vec::new(),
        open_within: None,
    });
    let keys = ActionKeys {
        cooldown_of: Some(ambush),
        ..cast.keys(
            Some(names.when()),
            reload(240_000),
            &text_id("action-power-ambush-2"),
        )
    };
    let expected = ImportedAction {
        keys,
        made: MadeSection::Cast(cast),
    };
    assert_eq!(import.actions[&demo_ambush], expected);
    // The drone: one, at its aim, of no scatter, above its aim as the engine flies it.
    let names = PowerNames::of("Drone").unwrap();
    let cast = PowerCast::Spawn(PowerSpawn {
        own: SpawnedUnits {
            unit_type: declared("spydrone"),
            shape: SpawnShape {
                count: NonZeroU16::MIN,
                scatter: None,
            },
        },
        levels: Vec::new(),
        open_within: None,
    });
    let expected = ImportedAction {
        keys: cast.keys(
            Some(names.when()),
            reload(90_000),
            &text_id("action-power-drone"),
        ),
        made: MadeSection::Cast(cast),
    };
    assert_eq!(import.actions[&drone], expected);
    let table = Toml::write(&import.actions[&drone].table());
    assert!(!table.contains("count"), "{table}");
    assert!(!table.contains("first"), "{table}");
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Power(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Command_Ambush", PowerDropCause::SpawnLeftovers),
            ("Command_Pair", PowerDropCause::NoMarker),
            ("Command_Nobody", PowerDropCause::Spawn),
            ("Command_Mixed", PowerDropCause::NoMarker),
        ]
    );
}

#[test]
fn a_construct_power_is_a_build_of_its_start_that_lives_its_time_and_becomes_its_tunnel() {
    // Sneak Attack: the center's construct button places its start as a build at once, anywhere,
    // whole, on its player's timer, while the center holds the science's tag; the start lives its
    // 5000 ms and becomes its tunnel where it died, which keeps none of its damage. A start of no
    // fixed life drops its button.
    const OBJECTS: &str = "\
        Object Center\n CommandSet = CenterSet\n\
         Behavior = OCLSpecialPower M1\n  SpecialPowerTemplate = Sneak\n  OCL = SneakStart\n\
          CreateLocation = CREATE_AT_LOCATION\n End\n\
         Behavior = OCLSpecialPower M2\n  SpecialPowerTemplate = Fleeting\n  OCL = FleetingStart\n\
          CreateLocation = CREATE_AT_LOCATION\n End\n\
        End\n\
        Object Start\n\
         Behavior = LifetimeUpdate M1\n  MinLifetime = 5000\n  MaxLifetime = 5000\n End\n\
         Behavior = CreateObjectDie M2\n  CreationList = SneakTunnel\n\
          TransferPreviousHealth = Yes\n End\n\
        End\n\
        Object Fleeting\n\
         Behavior = LifetimeUpdate M1\n  MinLifetime = 1000\n  MaxLifetime = 2000\n End\n\
         Behavior = CreateObjectDie M2\n  CreationList = SneakTunnel\n End\n\
        End\n\
        Object Tunnel\nEnd\n";
    const LISTS: &str = "\
        ObjectCreationList SneakStart\n CreateObject\n  ObjectNames = Start\n End\nEnd\n\
        ObjectCreationList FleetingStart\n CreateObject\n  ObjectNames = Fleeting\n End\nEnd\n\
        ObjectCreationList SneakTunnel\n CreateObject\n  ObjectNames = Tunnel\n End\nEnd\n";
    const POWERS: &str = "\
        SpecialPower Sneak\n ReloadTime = 150000\n RequiredScience = SCIENCE_Sneak\n\
         SharedSyncedTimer = Yes\nEnd\n\
        SpecialPower Fleeting\n ReloadTime = 1000\n RequiredScience = SCIENCE_Sneak\nEnd\n";
    const SETS: &str = "CommandSet CenterSet\n 1 = Command_Sneak\n 2 = Command_Fleeting\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Sneak\n Command = SPECIAL_POWER_CONSTRUCT\n SpecialPower = Sneak\nEnd\n\
        CommandButton Command_Fleeting\n Command = SPECIAL_POWER_CONSTRUCT\n\
         SpecialPower = Fleeting\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.creation_lists.read(LISTS.as_bytes()).unwrap();
    rules.powers.read(POWERS.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    let center = rules.objects.named("Center").unwrap();
    names.unit_type(center, &rules).unwrap();
    let produced = Produced::of(&rules, names, Additions::default());
    let import = &produced.import;
    let sneak = declared("power_sneak");
    let additions = &produced.stores.additions;
    assert_eq!(
        additions.commands(&TypeName::named("center")),
        std::slice::from_ref(&sneak)
    );
    let reload = PowerReload {
        reload_ms: 150_000,
        holder: CooldownHolder::Player,
        public: false,
    };
    let names = PowerNames::of("Sneak").unwrap();
    let keys = ActionKeys {
        windup_ms: Some(Ranked::One(Number::from(0))),
        ..reload.keys(Some(names.when()), &text_id("action-power-sneak"))
    };
    let build = BuildData {
        unit_type: declared("start"),
        requires: None,
        construct: ConstructData::Alone,
        start: BuildStart::Order,
        start_life: Some(Share::ALL),
        cancel_refund: None,
        placement: None,
        life_ms: NonZeroU32::new(5000),
    };
    let expected = ImportedAction {
        keys,
        made: MadeSection::Build(build),
    };
    assert_eq!(import.actions[&sneak], expected);
    let table = Toml::write(&import.actions[&sneak].table());
    assert!(table.contains("range = \"global\""), "{table}");
    // The start's one death action spawns its tunnel where it died.
    let death = declared("death_sneaktunnel");
    let deaths = &additions.get(&TypeName::named("start")).unwrap().deaths;
    assert_eq!(deaths, std::slice::from_ref(&death));
    let becomes = ImportedAction {
        keys: ActionKeys::new(Targeting::None),
        made: MadeSection::Becomes(declared("tunnel")),
    };
    assert_eq!(import.actions[&death], becomes);
    let table = Toml::write(&import.actions[&death].table());
    assert!(table.contains("kind = \"death\""), "{table}");
    assert!(table.contains("to = \"source\""), "{table}");
    assert!(table.contains("unit_type = \"tunnel\""), "{table}");
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Power(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Start", PowerDropCause::ConstructHealth),
            ("Command_Fleeting", PowerDropCause::Construct),
        ]
    );
}

#[test]
fn a_power_whose_list_orders_an_attack_is_a_cast_of_its_buildings_attack_under_its_slots_lock() {
    // A storm's power, of no `CreateLocation`, at the edge near its building by default, orders
    // its building's attack of its point with `PRIMARY` for 9 shots, as `AttackNugget::create`
    // attacks wherever its list is made; its own timer, public. Its `PRIMARY`, which no choice
    // takes, fires under its slot's lock alone. A building of no weapon in the slot, one whose
    // weapon in it drops, of no delay between its shots, one of an attack of no shot, and one of
    // an attack and a creation, drop their buttons.
    const OBJECTS: &str = "\
        Object Storm\n CommandSet = StormSet\n\
         WeaponSet\n  Conditions = None\n  Weapon = PRIMARY StormGun\n\
          AutoChooseSources = PRIMARY NONE\n End\n\
         Behavior = OCLSpecialPower M1\n  SpecialPowerTemplate = Storm\n  OCL = Storm\n End\n\
        End\n\
        Object Bare\n CommandSet = BareSet\n\
         Behavior = OCLSpecialPower M1\n  SpecialPowerTemplate = Storm\n  OCL = Storm\n End\n\
        End\n\
        Object Jammed\n CommandSet = JammedSet\n\
         WeaponSet\n  Conditions = None\n  Weapon = PRIMARY DudGun\n\
          AutoChooseSources = PRIMARY NONE\n End\n\
         Behavior = OCLSpecialPower M1\n  SpecialPowerTemplate = Storm\n  OCL = Storm\n End\n\
        End\n\
        Object Dud\n CommandSet = DudSet\n\
         WeaponSet\n  Conditions = None\n  Weapon = PRIMARY StormGun\n End\n\
         Behavior = OCLSpecialPower M1\n  SpecialPowerTemplate = Dud\n  OCL = Dud\n End\n\
         Behavior = OCLSpecialPower M2\n  SpecialPowerTemplate = Mixed\n  OCL = Mixed\n\
          CreateLocation = CREATE_AT_LOCATION\n End\nEnd\n";
    const LISTS: &str = "\
        ObjectCreationList Storm\n Attack\n  WeaponSlot = PRIMARY\n  NumberOfShots = 9\n End\nEnd\n\
        ObjectCreationList Dud\n Attack\n  NumberOfShots = 0\n End\nEnd\n\
        ObjectCreationList Mixed\n Attack\n End\n CreateObject\n  ObjectNames = Storm\n End\n\
         End\n";
    const POWERS: &str = "\
        SpecialPower Storm\n ReloadTime = 300000\n PublicTimer = Yes\nEnd\n\
        SpecialPower Dud\n ReloadTime = 1000\nEnd\n\
        SpecialPower Mixed\n ReloadTime = 1000\nEnd\n";
    const SETS: &str = "\
        CommandSet StormSet\n 1 = Command_Storm\nEnd\n\
        CommandSet BareSet\n 1 = Command_Bare\nEnd\n\
        CommandSet JammedSet\n 1 = Command_Jammed\nEnd\n\
        CommandSet DudSet\n 1 = Command_Dud\n 2 = Command_Mixed\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Storm\n Command = SPECIAL_POWER\n SpecialPower = Storm\nEnd\n\
        CommandButton Command_Bare\n Command = SPECIAL_POWER\n SpecialPower = Storm\nEnd\n\
        CommandButton Command_Jammed\n Command = SPECIAL_POWER\n SpecialPower = Storm\nEnd\n\
        CommandButton Command_Dud\n Command = SPECIAL_POWER\n SpecialPower = Dud\nEnd\n\
        CommandButton Command_Mixed\n Command = SPECIAL_POWER\n SpecialPower = Mixed\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.creation_lists.read(LISTS.as_bytes()).unwrap();
    rules.powers.read(POWERS.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    let weapons = "Weapon StormGun\n AttackRange = 999999\n DelayBetweenShots = 1000\nEnd\n\
        Weapon DudGun\n AttackRange = 999999\nEnd\n";
    rules.weapons.read(weapons.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for producer in ["Storm", "Bare", "Jammed", "Dud"] {
        let producer = rules.objects.named(producer).unwrap();
        names.unit_type(producer, &rules).unwrap();
    }
    let produced = Produced::of(&rules, names, Additions::default());
    let id = declared("power_storm");
    let storm = produced
        .stores
        .additions
        .commands(&TypeName::named("storm"));
    assert_eq!(storm, std::slice::from_ref(&id));
    let cast = PowerCast::Attack {
        modifier: declared("weapon_lock_primary"),
        shots: NonZeroU8::new(9).unwrap(),
    };
    let own = PowerReload {
        reload_ms: 300_000,
        holder: CooldownHolder::Unit,
        public: true,
    };
    let expected = ImportedAction {
        keys: cast.keys(None, own, &text_id("action-power-storm")),
        made: MadeSection::Cast(cast),
    };
    assert_eq!(produced.import.actions[&id], expected);
    let table = Toml::write(&produced.import.actions[&id].table());
    for line in [
        "targeting = \"point\"",
        "range = \"global\"",
        "cooldown_ms = 300000",
        "public = true",
        "[on_resolve.attack]\nmodifier = \"weapon_lock_primary\"\nshots = 9",
    ] {
        assert!(table.contains(line), "{line} of {table}");
    }
    for absent in ["delivery", "on_hit", "params"] {
        assert!(!table.contains(absent), "{absent} of {table}");
    }
    assert_eq!(
        produced.stores.modifiers.of("weapon_lock_primary"),
        &ImportedModifier::tagged(&declared("weapon_lock_primary"))
    );
    for unit in ["bare", "jammed", "dud"] {
        let commands = produced.stores.additions.commands(&TypeName::named(unit));
        assert!(commands.is_empty(), "{unit}");
    }
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Power(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Command_Bare", PowerDropCause::Attack),
            ("Command_Dud", PowerDropCause::Attack),
            ("Command_Mixed", PowerDropCause::NoMarker),
            ("Command_Jammed", PowerDropCause::Attack),
        ]
    );
}

#[test]
fn a_power_whose_list_fires_a_neutron_missile_is_a_cast_of_the_missile_whose_end_spawns_its_blast()
{
    // A silo's power fires its weapon's neutron missile at its point from the silo, whose end
    // spawns its blast on the silo's team, dying at its slow death's midpoint: of a death of
    // ⌈3,501 × 0.03⌉ = 106 frames, from ⌊0.35 × 106⌋ = 37 frames, 1,233 ms, to ⌊0.65 × 106⌋ =
    // 68 frames, 2,266 ms. Its flight and its blasts' topple are losses. A list that fires a
    // weapon of no neutron missile, and one that fires none, drop their buttons
    // (09-zero-hour.md, The Nuclear Missile is a cast of its missile).
    const OBJECTS: &str = "\
        Object Silo\n CommandSet = SiloSet\n\
         Behavior = OCLSpecialPower M1\n  SpecialPowerTemplate = Nuke\n  OCL = Nuke\n\
          CreateLocation = CREATE_AT_LOCATION\n End\n\
         Behavior = OCLSpecialPower M2\n  SpecialPowerTemplate = Dud\n  OCL = Dud\n\
          CreateLocation = CREATE_AT_LOCATION\n End\n\
         Behavior = OCLSpecialPower M3\n  SpecialPowerTemplate = Empty\n  OCL = Empty\n\
          CreateLocation = CREATE_AT_LOCATION\n End\n\
         Behavior = MissileLauncherBuildingUpdate M4\n  SpecialPowerTemplate = Nuke\n\
          DoorOpenTime = 8000\n  DoorWaitOpenTime = 2000\n  DoorCloseTime = 7000\n\
          DoorOpeningFX = Opening\n End\n\
        End\n\
        Object Missile\n\
         Body = ActiveBody M1\n  MaxHealth = 100\n End\n\
         Behavior = NeutronMissileUpdate M2\n  ForwardDamping = 0.1\n  RelativeSpeed = 2.0\n\
          TargetFromDirectlyAbove = 500\n End\n\
         Behavior = NeutronMissileSlowDeathBehavior M3\n  DestructionDelay = 3501\n\
          Blast1Enabled = Yes\n  Blast1Delay = 1180\n  Blast1OuterRadius = 210\n\
          Blast1MaxDamage = 3500\n End\n\
         Geometry = CYLINDER\n  GeometryMajorRadius = 7.0\n  GeometryHeight = 60.0\n\
        End\n\
        Object Rock\n\
         Behavior = NeutronMissileUpdate M1\n  ForwardDamping = 0.1\n End\n\
        End\n";
    const WEAPONS: &str = "\
        Weapon NukeWeapon\n ProjectileObject = Missile\nEnd\n\
        Weapon RockWeapon\n ProjectileObject = Rock\nEnd\n";
    const LISTS: &str = "\
        ObjectCreationList Nuke\n FireWeapon\n  Weapon = NukeWeapon\n End\nEnd\n\
        ObjectCreationList Dud\n FireWeapon\n  Weapon = RockWeapon\n End\nEnd\n\
        ObjectCreationList Empty\n FireWeapon\n End\nEnd\n";
    const POWERS: &str = "\
        SpecialPower Nuke\n ReloadTime = 360000\n PublicTimer = Yes\nEnd\n\
        SpecialPower Dud\n ReloadTime = 1000\nEnd\n\
        SpecialPower Empty\n ReloadTime = 1000\nEnd\n";
    const SETS: &str = "\
        CommandSet SiloSet\n 1 = Command_Nuke\n 2 = Command_Dud\n 3 = Command_Empty\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Nuke\n Command = SPECIAL_POWER\n SpecialPower = Nuke\nEnd\n\
        CommandButton Command_Dud\n Command = SPECIAL_POWER\n SpecialPower = Dud\nEnd\n\
        CommandButton Command_Empty\n Command = SPECIAL_POWER\n SpecialPower = Empty\nEnd\n";
    let mut files = ObjectFiles::default();
    files.read(OBJECTS.as_bytes()).unwrap();
    let mut weapons = WeaponIni::default();
    weapons.read(WEAPONS.as_bytes()).unwrap();
    weapons.add_neutron_blasts(&mut files);
    let mut rules = ZeroHourRules::of_objects(files.finish());
    rules.weapons = weapons;
    rules.creation_lists.read(LISTS.as_bytes()).unwrap();
    rules.powers.read(POWERS.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    names
        .unit_type(rules.objects.named("Silo").unwrap(), &rules)
        .unwrap();
    let produced = Produced::of(&rules, names, Additions::default());
    let id = declared("power_nuke");
    let silo = produced.stores.additions.commands(&TypeName::named("silo"));
    assert_eq!(silo, std::slice::from_ref(&id));
    // The silo's door follows the power's action, its times as its module gives them
    // (12-client.md, A door may follow its action's cooldown).
    let door = ActionDoor {
        action: id.clone(),
        drives: DoorDrive::FirstDoor,
        lead_ms: 0,
        opening_ms: 8000,
        open_ms: 2000,
        closing_ms: 7000,
    };
    assert_eq!(
        produced.import.doors,
        BTreeMap::from([(TypeName::named("silo"), door)])
    );
    let cast = PowerCast::Missile {
        weapon: "NukeWeapon".to_owned(),
        missile: declared("missile"),
        blast: BlastSpawn {
            unit_type: declared("missileneutronblast"),
            life_ms: [1233, 2266],
        },
    };
    let own = PowerReload {
        reload_ms: 360_000,
        holder: CooldownHolder::Unit,
        public: true,
    };
    let expected = ImportedAction {
        keys: cast.keys(None, own, &text_id("action-power-nuke")),
        made: MadeSection::Cast(cast),
    };
    assert_eq!(produced.import.actions[&id], expected);
    let table = Toml::write(&produced.import.actions[&id].table());
    for line in [
        "targeting = \"point\"",
        "[delivery]\nprojectile = \"missile\"",
        "[on_end.spawn]\ndies = true\nduration_ms = 1233\nduration_ms_max = 2266\n\
         unit_type = \"missileneutronblast\"",
    ] {
        assert!(table.contains(line), "{line} of {table}");
    }
    assert_eq!(
        produced.types,
        ["missile", "missileneutronblast", "silo"].map(TypeName::named)
    );
    // The effects play the weapon's look for the power's missile, as for a weapon's.
    let shot = ConvertedShot {
        action: &id,
        shot: WeaponShot::Projectile(&declared("missile")),
    };
    assert_eq!(
        produced.import.fired_shots().collect::<Vec<_>>(),
        [("NukeWeapon", shot)]
    );
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Power(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Command_Nuke", PowerDropCause::NeutronFlight),
            ("Command_Nuke", PowerDropCause::NeutronBlast),
            ("Command_Dud", PowerDropCause::Fired),
            ("Command_Empty", PowerDropCause::NoMarker),
        ]
    );
}

#[test]
fn a_cannons_power_is_a_cast_of_its_beam_which_its_building_drives() {
    // The uplink's power spawns its beam at its point, tied to it, for its travel of 2.5 s, its
    // firing of 10 s and its shrink of 2 s, 14.5 s; the uplink drives it at 20 m a second, or 40
    // after two moves within 500 ms, and ends it within its travel and shrink, 4.5 s, as it is
    // disabled; the beam goes from its travel on. The violet, of another laser, fires the uplink's
    // beam, a loss, and drives its own; the wide, of another firing, drops its button; the x-ray,
    // of the uplink's cannon after them but for its antenna, fires the uplink's beam. Each beam's
    // leftovers are a loss. Each building's antenna deploys by the power: it rises over its
    // 4,667 ms, ⌈140.01⌉ = 141 frames, 4,700 ms, the x-ray's over 3,000, up to 2,000 before the
    // power is ready, stands through the beam's firing and shrink, 12 s, and packs over its
    // travel (09-zero-hour.md, The Particle Cannon's beam is a unit its building drives;
    // 04-capabilities/production.md, A tied unit may be driven; 12-client.md, A door may
    // follow its action's cooldown).
    const POWERS: &str = "SpecialPower Uplink\n ReloadTime = 240000\n PublicTimer = Yes\nEnd\n";
    const SETS: &str = "CommandSet UplinkSet\n 1 = Command_Uplink\nEnd\n";
    const BUTTONS: &str =
        "CommandButton Command_Uplink\n Command = SPECIAL_POWER\n SpecialPower = Uplink\nEnd\n";
    let cannon = |firing, laser, raise| {
        format!(
            " CommandSet = UplinkSet\n\
             Behavior = ParticleUplinkCannonUpdate M1\n  SpecialPowerTemplate = Uplink\n\
              RaiseAntennaTime = {raise}\n  ReadyDelayTime = 2000\n\
              TotalFiringTime = {firing}\n  DamagePerSecond = 400\n  TotalDamagePulses = 40\n\
              WidthGrowTime = 2000\n  BeamTravelTime = 2500\n  ParticleBeamLaserName = {laser}\n\
              ManualDrivingSpeed = 20\n  ManualFastDrivingSpeed = 40\n\
              DoubleClickToFastDriveDelay = 500\n End\n"
        )
    };
    let laser = |name| {
        format!("Object {name}\n Draw = W3DLaserDraw M1\n  OuterBeamWidth = 26.0\n End\nEnd\n")
    };
    let objects = [
        format!("Object Uplink\n{}End\n", cannon(10000, "Laser", 4667)),
        format!("Object Violet\n{}End\n", cannon(10000, "Purple", 4667)),
        format!("Object Wide\n{}End\n", cannon(6000, "Laser", 4667)),
        format!("Object Xray\n{}End\n", cannon(10000, "Laser", 3000)),
        laser("Laser"),
        laser("Purple"),
    ]
    .concat();
    let mut files = ObjectFiles::default();
    files.read(objects.as_bytes()).unwrap();
    let mut weapons = WeaponIni::default();
    weapons.add_uplink_beams(&mut files);
    let mut rules = ZeroHourRules::of_objects(files.finish());
    rules.weapons = weapons;
    rules.powers.read(POWERS.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for building in ["Uplink", "Violet", "Wide", "Xray"] {
        let building = rules.objects.named(building).unwrap();
        names.unit_type(building, &rules).unwrap();
    }
    let produced = Produced::of(&rules, names, Additions::default());
    let fired = ScriptPress::Power("Uplink".to_owned());
    let fired = produced.import.script_press(&rules, &fired).orders;
    let own = PressedPower {
        at_once: true,
        own: true,
    };
    assert_eq!(fired.len(), 3);
    assert!(fired.iter().all(|press| press.power.as_ref() == Some(&own)));
    let id = declared("power_uplink");
    for building in ["uplink", "violet", "xray"] {
        let commands = produced
            .stores
            .additions
            .commands(&TypeName::named(building));
        assert_eq!(commands, std::slice::from_ref(&id), "{building}");
    }
    assert!(
        produced
            .stores
            .additions
            .commands(&TypeName::named("wide"))
            .is_empty()
    );
    let cast = PowerCast::Beam {
        beam: declared("uplinkbeam"),
        life_ms: 14_500,
    };
    let own = PowerReload {
        reload_ms: 240_000,
        holder: CooldownHolder::Unit,
        public: true,
    };
    let expected = ImportedAction {
        keys: cast.keys(None, own, &text_id("action-power-uplink")),
        made: MadeSection::Cast(cast),
    };
    assert_eq!(produced.import.actions[&id], expected);
    let table = Toml::write(&produced.import.actions[&id].table());
    for line in [
        "targeting = \"point\"",
        "[on_resolve.spawn]\ndies = false\nduration_ms = 14500\ntethered = \"leaves\"\n\
         unit_type = \"uplinkbeam\"",
    ] {
        assert!(table.contains(line), "{line} of {table}");
    }
    let meters = |meters| Distance::new(Num::int(meters)).unwrap();
    let drive = DriveData {
        speed: meters(20),
        fast: Some(DriveFastData {
            speed: meters(40),
            within_ms: 500,
        }),
        cut_ms: Some(4500),
    };
    for building in ["uplink", "violet", "xray"] {
        let added = produced.added(&TypeName::named(building));
        assert_eq!(added.drive, Some(drive), "{building}");
    }
    assert_eq!(produced.added(&TypeName::named("wide")).drive, None);
    let antenna = |opening_ms| ActionDoor {
        action: id.clone(),
        drives: DoorDrive::Deploy,
        lead_ms: 2000,
        opening_ms,
        open_ms: 12_000,
        closing_ms: 2500,
    };
    assert_eq!(
        produced.import.doors,
        BTreeMap::from([
            (TypeName::named("uplink"), antenna(4700)),
            (TypeName::named("violet"), antenna(4700)),
            (TypeName::named("xray"), antenna(3000)),
        ])
    );
    let beam = produced.added(&TypeName::named("uplinkbeam"));
    assert_eq!(beam.driven, Some(DrivenData { delay_ms: 2500 }));
    assert_eq!(
        produced.types,
        ["uplink", "uplinkbeam", "violet", "wide", "xray"].map(TypeName::named)
    );
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Power(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Command_Uplink", PowerDropCause::BeamLeftovers),
            ("Command_Uplink", PowerDropCause::BeamLook),
            ("Command_Uplink", PowerDropCause::OtherLists),
        ]
    );
}

#[test]
fn a_power_at_the_edge_is_a_cast_of_a_run_whose_drops_deliver_its_bombs() {
    // Carpet, of `SCIENCE_Carpet` and created at the edge near its source by default, sends 3
    // bombers of a 500 ms door delay 1.5 × 400 = 600 m back, 35 m apart, closing half on the lead,
    // each drop but the lead's within 100 m, each waiting up to 3000 ms, dropping 15 bombs every
    // 300 ms within 400 m, or 450 m as they close in, trying twice, then gone at once; every time
    // a whole count of frames: 300 ms is 9 frames, 300 ms again. Its drop's offset and variance,
    // and its bomb's height over structures, are lost. Levels sends Carpet's run, or at
    // `SCIENCE_Carpet3` Heavy's two, whose first bomb homes and whose second bomber starts at
    // rest, each lost. Daisy's shell makes its gas as it dies, which falls and fires as it dies,
    // its debris and the gas's height over structures lost; Field's cluster lays its mines as it
    // dies, their scoot lost; Leaflet's container lands its leaflets' area as it dies, and
    // Pulse's bomb its spheroid's, each reach lost, and Shy's, which spares its player's
    // buildings, drops. Para's troopers ride parachutes to
    // its point, moved to ground they may stand on within 500 m, their free fall lost; Carpet's
    // bombs keep its aim, its move lost; Drift's sink straight down, their drift lost. Hog, created
    // at the edge farthest from its target, fires 2 rockets a drop until its 6 bones, which set
    // off its missile's weapon where they end, and dives and strafes with its own gun; their
    // bones, their inherited velocity and its strafe's effect lost. A dud of no death weapon, a payload in a container of no parachute, a power
    // at the edge nearest its target, a level of a list that makes more than its delivery, a list that does, a
    // transport of no delivery, a formation of no aircraft, a shell whose gas is thrown, rockets
    // that do not divide their bones, rockets of no weapon and a strafe of a slot of no weapon
    // drop. The zone sends Para's run at
    // itself each 120000 ms once built, and Drift's each 3000 ms, its interval run on while it is
    // disabled; its list of no delivery, its delays that spread, its list made where it stands, its
    // delay of no frame drop, each cause once. Its faction's lists wait for a player of the faction:
    // America's sends Para's run each 120000 ms while its player holds America's modifier, and
    // Nobody's, of a side no player plays, is never made, and converts to nothing; its wait that
    // runs on through a capture by a player of the same faction is lost.
    // (09-zero-hour.md, A pad delivers by its owner's faction)
    const OBJECTS: &str = "\
        Object Zone\n\
         Behavior = OCLUpdate M1\n  OCL = Para\n  MinDelay = 120000\n  MaxDelay = 120000\n\
          CreateAtEdge = Yes\n End\n\
         Behavior = OCLUpdate M2\n  OCL = Drift\n  MinDelay = 3000\n  MaxDelay = 3000\n\
          CreateAtEdge = Yes\n End\n\
         Behavior = OCLUpdate M3\n  OCL = Grounded\n  MinDelay = 1000\n  MaxDelay = 1000\n\
          CreateAtEdge = Yes\n End\n\
         Behavior = OCLUpdate M4\n  OCL = Para\n  MinDelay = 1000\n  MaxDelay = 2000\n\
          CreateAtEdge = Yes\n End\n\
         Behavior = OCLUpdate M5\n  OCL = Para\n  MinDelay = 1000\n  MaxDelay = 1000\n End\n\
         Behavior = OCLUpdate M6\n  FactionOCL = Faction:America OCL:Para\n\
          FactionOCL = Faction:Nobody OCL:Drift\n  MinDelay = 120000\n  MaxDelay = 120000\n\
          FactionTriggered = Yes\n  CreateAtEdge = Yes\n End\n\
         Behavior = OCLUpdate M7\n  OCL = Para\n  CreateAtEdge = Yes\n End\nEnd\n\
        Object Center\n CommandSet = CenterSet\n\
         Behavior = OCLSpecialPower M1\n  SpecialPowerTemplate = Carpet\n  OCL = Carpet\n\
          OCLAdjustPositionToPassable = Yes\n End\n\
         Behavior = OCLSpecialPower M2\n  SpecialPowerTemplate = Cutter\n  OCL = Cutter\n End\n\
         Behavior = OCLSpecialPower M3\n  SpecialPowerTemplate = Para\n  OCL = Para\n\
          OCLAdjustPositionToPassable = Yes\n End\n\
         Behavior = OCLSpecialPower M4\n  SpecialPowerTemplate = Above\n  OCL = Carpet\n\
          CreateLocation = CREATE_AT_EDGE_NEAR_TARGET\n End\n\
         Behavior = OCLSpecialPower M5\n  SpecialPowerTemplate = Levels\n  OCL = Carpet\n\
          UpgradeOCL = SCIENCE_Carpet3 Heavy\n End\n\
         Behavior = OCLSpecialPower M9\n  SpecialPowerTemplate = Leveled\n  OCL = Carpet\n\
          UpgradeOCL = SCIENCE_Carpet2 Mixed\n End\n\
         Behavior = OCLSpecialPower M6\n  SpecialPowerTemplate = Mixed\n  OCL = Mixed\n End\n\
         Behavior = OCLSpecialPower M7\n  SpecialPowerTemplate = Grounded\n  OCL = Grounded\n\
          End\n\
         Behavior = OCLSpecialPower M8\n  SpecialPowerTemplate = Lone\n  OCL = Lone\n End\n\
         Behavior = OCLSpecialPower M10\n  SpecialPowerTemplate = Daisy\n  OCL = Daisy\n End\n\
         Behavior = OCLSpecialPower M11\n  SpecialPowerTemplate = Fizzle\n  OCL = Fizzle\n\
          End\n\
         Behavior = OCLSpecialPower M12\n  SpecialPowerTemplate = Drift\n  OCL = Drift\n End\n\
         Behavior = OCLSpecialPower M13\n  SpecialPowerTemplate = Boxed\n  OCL = Boxed\n End\n\
         Behavior = OCLSpecialPower M14\n  SpecialPowerTemplate = Hog\n  OCL = Hog\n\
          CreateLocation = CREATE_AT_EDGE_FARTHEST_FROM_TARGET\n End\n\
         Behavior = OCLSpecialPower M15\n  SpecialPowerTemplate = Uneven\n  OCL = Uneven\n\
          CreateLocation = CREATE_AT_EDGE_FARTHEST_FROM_TARGET\n End\n\
         Behavior = OCLSpecialPower M16\n  SpecialPowerTemplate = Blank\n  OCL = Blank\n End\n\
         Behavior = OCLSpecialPower M17\n  SpecialPowerTemplate = Jam\n  OCL = Jam\n End\n\
         Behavior = OCLSpecialPower M18\n  SpecialPowerTemplate = Field\n  OCL = Field\n End\n\
        End\n\
        Object Base\n CommandSet = BaseSet\n\
         Behavior = OCLSpecialPower M1\n  SpecialPowerTemplate = Leaflet\n  OCL = Leaflet\n\
          End\n\
         Behavior = OCLSpecialPower M2\n  SpecialPowerTemplate = Pulse\n  OCL = Pulse\n End\n\
         Behavior = OCLSpecialPower M3\n  SpecialPowerTemplate = Shy\n  OCL = Shy\n End\n\
        End\n\
        Object Leaflets\n KindOf = PROJECTILE\n Locomotor = SET_NORMAL None\n\
         Body = ActiveBody M1\n  MaxHealth = 100.0\n  InitialHealth = 100.0\n End\n\
         Behavior = PhysicsBehavior M2\n  AerodynamicFriction = 1\n End\n\
         Behavior = HeightDieUpdate M3\n  TargetHeight = 5.0\n End\n\
         Behavior = LeafletDropBehavior M4\n  DisabledDuration = 20000\n  Delay = 2500\n\
          AffectRadius = 110.0\n End\nEnd\n\
        Object Pulse\n KindOf = PROJECTILE\n Locomotor = SET_NORMAL None\n\
         Body = ActiveBody M1\n  MaxHealth = 100.0\n  InitialHealth = 100.0\n End\n\
         Behavior = PhysicsBehavior M2\n  AerodynamicFriction = 1\n End\n\
         Behavior = HeightDieUpdate M3\n  TargetHeight = 15.0\n End\n\
         Behavior = CreateObjectDie M4\n  CreationList = Spheroids\n End\nEnd\n\
        Object Spheroid\n KindOf = NO_COLLIDE\n\
         Behavior = EMPUpdate M1\n  DisabledDuration = 30000\n  Lifetime = 3000\n\
          StartFadeTime = 300\n End\nEnd\n\
        Object Shy\n KindOf = PROJECTILE\n Locomotor = SET_NORMAL None\n\
         Body = ActiveBody M1\n  MaxHealth = 100.0\n  InitialHealth = 100.0\n End\n\
         Behavior = PhysicsBehavior M2\n  AerodynamicFriction = 1\n End\n\
         Behavior = HeightDieUpdate M3\n  TargetHeight = 15.0\n End\n\
         Behavior = CreateObjectDie M4\n  CreationList = ShySpheroids\n End\nEnd\n\
        Object ShySpheroid\n\
         Behavior = EMPUpdate M1\n  DoesNotAffectMyOwnBuildings = Yes\n End\nEnd\n\
        Object Cluster\n KindOf = PROJECTILE\n Locomotor = SET_NORMAL None\n\
         Body = ActiveBody M1\n  MaxHealth = 100.0\n  InitialHealth = 100.0\n End\n\
         Behavior = PhysicsBehavior M2\n  AerodynamicFriction = 1\n End\n\
         Behavior = HeightDieUpdate M3\n  TargetHeight = 60.0\n End\n\
         Behavior = GenerateMinefieldBehavior M4\n  MineName = Mine\n\
          DistanceAroundObject = 80\n  GenerateOnlyOnDeath = Yes\n  SmartBorder = Yes\n\
          SmartBorderSkipInterior = No\n  AlwaysCircular = Yes\n End\nEnd\n\
        Object Mine\n KindOf = MINE IMMOBILE\n\
         Behavior = MinefieldBehavior M1\n  ScootFromStartingPointTime = 1000\n End\n\
         Geometry = CYLINDER\n GeometryMajorRadius = 30.0\n GeometryHeight = 5.0\nEnd\n\
        Object Rocket\n KindOf = PROJECTILE\n Behavior = DumbProjectileBehavior M1\n End\nEnd\n\
        Object Trooper\n KindOf = INFANTRY\n Locomotor = SET_NORMAL TankTreads\nEnd\n\
        Object Chute\n KindOf = PARACHUTE\n Locomotor = SET_NORMAL ChuteCanopy\n\
         Behavior = ParachuteContain M1\n  ParachuteOpenDist = 25.0\n\
          AllowInsideKindOf = INFANTRY\n End\nEnd\n\
        Object Canopy\n Locomotor = SET_NORMAL ChuteCanopy\n\
         Behavior = ParachuteContain M1\n  AllowInsideKindOf = INFANTRY\n End\nEnd\n\
        Object Bomber\n KindOf = VEHICLE AIRCRAFT\n Locomotor = SET_NORMAL RaptorWings\n\
         WeaponSet\n  Conditions = PLAYER_UPGRADE\n  Weapon = PRIMARY HogMissile\n End\n\
         WeaponSet\n  Conditions = None\n  Weapon = PRIMARY Vulcan\n End\n\
         Behavior = DeliverPayloadAIUpdate M1\n  DoorDelay = 500\n End\n\
         Geometry = CYLINDER\n GeometryMajorRadius = 6.5\n GeometryHeight = 20.0\nEnd\n\
        Object Bomb\n KindOf = PROJECTILE\n Locomotor = SET_NORMAL None\n\
         Body = ActiveBody M1\n  MaxHealth = 100.0\n  InitialHealth = 100.0\n End\n\
         Behavior = PhysicsBehavior M2\n  AerodynamicFriction = 1\n End\n\
         Behavior = FireWeaponWhenDeadBehavior M3\n  DeathWeapon = BombWeapon\n\
          StartsActive = Yes\n End\n\
         Behavior = HeightDieUpdate M4\n  TargetHeight = 1.0\n\
          TargetHeightIncludesStructures = Yes\n End\nEnd\n\
        Object Smart\n KindOf = PROJECTILE\n Locomotor = SET_NORMAL None\n\
         Body = ActiveBody M1\n  MaxHealth = 100.0\n  InitialHealth = 100.0\n End\n\
         Behavior = PhysicsBehavior M2\n  AerodynamicFriction = 2\n End\n\
         Behavior = FireWeaponWhenDeadBehavior M3\n  DeathWeapon = BombWeapon\n\
          StartsActive = Yes\n End\n\
         Behavior = HeightDieUpdate M4\n  TargetHeight = 5.0\n End\n\
         Behavior = SmartBombTargetHomingUpdate M5\n End\nEnd\n\
        Object Dud\n Behavior = PhysicsBehavior M1\n  AerodynamicFriction = 1\n End\n\
         Behavior = HeightDieUpdate M2\n  TargetHeight = 50.0\n End\nEnd\n\
        Object Shell\n KindOf = PROJECTILE\n Locomotor = SET_NORMAL None\n\
         Body = ActiveBody M1\n  MaxHealth = 100.0\n  InitialHealth = 100.0\n End\n\
         Behavior = CreateObjectDie M2\n  CreationList = Explode\n End\n\
         Behavior = PhysicsBehavior M3\n  AerodynamicFriction = 1\n End\n\
         Behavior = HeightDieUpdate M4\n  TargetHeight = 50.0\n End\nEnd\n\
        Object Flung\n KindOf = PROJECTILE\n\
         Behavior = CreateObjectDie M1\n  CreationList = Fling\n End\n\
         Behavior = PhysicsBehavior M2\n  AerodynamicFriction = 1\n End\n\
         Behavior = HeightDieUpdate M3\n  TargetHeight = 50.0\n End\nEnd\n\
        Object Gas\n Body = ActiveBody M1\n  MaxHealth = 1.0\n  InitialHealth = 1.0\n End\n\
         Behavior = PhysicsBehavior M2\n  AerodynamicFriction = 7\n End\n\
         Behavior = HeightDieUpdate M3\n  TargetHeight = 40.0\n\
          TargetHeightIncludesStructures = Yes\n End\n\
         Behavior = SlowDeathBehavior M4\n  DestructionDelay = 1000\n\
          Weapon = FINAL GasWeapon\n End\nEnd\n";
    const LISTS: &str = "\
        ObjectCreationList Carpet\n DeliverPayload\n  Transport = Bomber\n  FormationSize = 3\n\
          FormationSpacing = 35.0\n  WeaponConvergenceFactor = 0.5\n  WeaponErrorRadius = 100\n\
          DelayDeliveryMax = 3000\n  Payload = Bomb 15\n  DeliveryDistance = 400\n\
          PreOpenDistance = 50\n  MaxAttempts = 2\n  DropDelay = 300\n\
          DropOffset = X:0 Y:0 Z:-2\n  DropVariance = X:30 Y:40 Z:0\n\
          SelfDestructObject = Yes\n  StartAtMaxSpeed = Yes\n End\nEnd\n\
        ObjectCreationList Heavy\n DeliverPayload\n  Transport = Bomber\n  Payload = Smart 2\n\
          StartAtMaxSpeed = Yes\n End\n DeliverPayload\n  Transport = Bomber\n\
          Payload = Bomb 4\n End\nEnd\n\
        ObjectCreationList Cutter\n DeliverPayload\n  Transport = Bomber\n  Payload = Dud\n End\n\
         End\n\
        ObjectCreationList Para\n DeliverPayload\n  Transport = Bomber\n  Payload = Trooper 5\n\
          PutInContainer = Chute\n  ParachuteDirectly = Yes\n  StartAtMaxSpeed = Yes\n End\n\
         End\n\
        ObjectCreationList Drift\n DeliverPayload\n  Transport = Bomber\n  Payload = Trooper 2\n\
          PutInContainer = Canopy\n  StartAtMaxSpeed = Yes\n End\nEnd\n\
        ObjectCreationList Boxed\n DeliverPayload\n  Transport = Bomber\n  Payload = Trooper\n\
          PutInContainer = Bomber\n  StartAtMaxSpeed = Yes\n End\nEnd\n\
        ObjectCreationList Mixed\n DeliverPayload\n  Transport = Bomber\n  Payload = Bomb\n End\n\
         CreateObject\n  ObjectNames = Bomb\n End\nEnd\n\
        ObjectCreationList Grounded\n DeliverPayload\n  Transport = Center\n  Payload = Bomb\n\
         End\nEnd\n\
        ObjectCreationList Lone\n DeliverPayload\n  Transport = Bomber\n  FormationSize = 0\n\
          Payload = Bomb\n End\nEnd\n\
        ObjectCreationList Field\n DeliverPayload\n  Transport = Bomber\n  Payload = Cluster\n\
          StartAtMaxSpeed = Yes\n End\nEnd\n\
        ObjectCreationList Leaflet\n DeliverPayload\n  Transport = Bomber\n  Payload = Leaflets\n\
          StartAtMaxSpeed = Yes\n End\nEnd\n\
        ObjectCreationList Pulse\n DeliverPayload\n  Transport = Bomber\n  Payload = Pulse\n\
          StartAtMaxSpeed = Yes\n End\nEnd\n\
        ObjectCreationList Shy\n DeliverPayload\n  Transport = Bomber\n  Payload = Shy\n\
          StartAtMaxSpeed = Yes\n End\nEnd\n\
        ObjectCreationList Spheroids\n CreateObject\n  ObjectNames = Spheroid\n End\nEnd\n\
        ObjectCreationList ShySpheroids\n CreateObject\n  ObjectNames = ShySpheroid\n End\nEnd\n\
        ObjectCreationList Daisy\n DeliverPayload\n  Transport = Bomber\n  Payload = Shell\n\
          StartAtMaxSpeed = Yes\n End\nEnd\n\
        ObjectCreationList Fizzle\n DeliverPayload\n  Transport = Bomber\n  Payload = Flung\n\
          StartAtMaxSpeed = Yes\n End\nEnd\n\
        ObjectCreationList Explode\n CreateObject\n  ObjectNames = Gas\n\
          Disposition = LIKE_EXISTING\n End\n CreateDebris\n  ModelNames = Shard\n  Count = 4\n\
          Disposition = SEND_IT_FLYING\n End\nEnd\n\
        ObjectCreationList Fling\n CreateObject\n  ObjectNames = Gas\n\
          Disposition = SEND_IT_FLYING\n End\nEnd\n\
        ObjectCreationList Hog\n DeliverPayload\n  Transport = Bomber\n  StartAtMaxSpeed = Yes\n\
          VisibleItemsDroppedPerInterval = 2\n  VisibleNumBones = 6\n\
          VisibleDropBoneBaseName = WeaponA\n  VisiblePayloadTemplateName = Rocket\n\
          VisiblePayloadWeaponTemplate = HogMissile\n  InheritTransportVelocity = Yes\n\
          DiveStartDistance = 500\n  DiveEndDistance = 300\n  StrafingWeaponSlot = PRIMARY\n\
          StrafeLength = 450\n  StrafeWeaponFX = FX_Hit\n End\nEnd\n\
        ObjectCreationList Jam\n DeliverPayload\n  Transport = Bomber\n  Payload = Bomb\n\
          DiveStartDistance = 500\n  DiveEndDistance = 300\n  StrafingWeaponSlot = SECONDARY\n\
         End\nEnd\n\
        ObjectCreationList Uneven\n DeliverPayload\n  Transport = Bomber\n\
          VisibleItemsDroppedPerInterval = 2\n  VisibleNumBones = 5\n\
          VisiblePayloadTemplateName = Rocket\n  VisiblePayloadWeaponTemplate = HogMissile\n\
         End\nEnd\n\
        ObjectCreationList Blank\n DeliverPayload\n  Transport = Bomber\n\
          VisibleItemsDroppedPerInterval = 1\n  VisibleNumBones = 1\n\
          VisiblePayloadTemplateName = Rocket\n  VisiblePayloadWeaponTemplate = Nothing\n\
         End\nEnd\n";
    const WEAPONS: &str = "Weapon HogMissile\n PrimaryDamage = 200.0\n PrimaryDamageRadius = 50.0\n\
         AttackRange = 350.0\n WeaponSpeed = 99999.0\nEnd\n\
        Weapon Vulcan\n PrimaryDamage = 10.0\n PrimaryDamageRadius = 4.0\n AttackRange = 450.0\n\
         WeaponSpeed = 999999.0\n DelayBetweenShots = 60\nEnd\n";
    const POWERS: &str = "\
        SpecialPower Carpet\n ReloadTime = 150000\n RequiredScience = SCIENCE_Carpet\n\
         SharedSyncedTimer = Yes\nEnd\n\
        SpecialPower Cutter\n ReloadTime = 1000\nEnd\n\
        SpecialPower Para\n ReloadTime = 1000\nEnd\n\
        SpecialPower Above\n ReloadTime = 1000\nEnd\n\
        SpecialPower Levels\n ReloadTime = 1000\nEnd\n\
        SpecialPower Leveled\n ReloadTime = 1000\nEnd\n\
        SpecialPower Mixed\n ReloadTime = 1000\nEnd\n\
        SpecialPower Grounded\n ReloadTime = 1000\nEnd\n\
        SpecialPower Lone\n ReloadTime = 1000\nEnd\n\
        SpecialPower Daisy\n ReloadTime = 1000\nEnd\n\
        SpecialPower Fizzle\n ReloadTime = 1000\nEnd\n\
        SpecialPower Drift\n ReloadTime = 1000\nEnd\n\
        SpecialPower Boxed\n ReloadTime = 1000\nEnd\n\
        SpecialPower Hog\n ReloadTime = 1000\nEnd\n\
        SpecialPower Uneven\n ReloadTime = 1000\nEnd\n\
        SpecialPower Blank\n ReloadTime = 1000\nEnd\n\
        SpecialPower Jam\n ReloadTime = 1000\nEnd\n\
        SpecialPower Field\n ReloadTime = 1000\nEnd\n\
        SpecialPower Leaflet\n ReloadTime = 1000\nEnd\n\
        SpecialPower Pulse\n ReloadTime = 1000\nEnd\n\
        SpecialPower Shy\n ReloadTime = 1000\nEnd\n";
    const SETS: &str = "CommandSet CenterSet\n 1 = Command_Carpet\n 2 = Command_Cutter\n\
         3 = Command_Para\n 4 = Command_Above\n 5 = Command_Levels\n 6 = Command_Mixed\n\
         7 = Command_Grounded\n 8 = Command_Lone\n 9 = Command_Leveled\n 10 = Command_Daisy\n\
         11 = Command_Fizzle\n 12 = Command_Drift\n 13 = Command_Boxed\n 14 = Command_Hog\n\
         15 = Command_Uneven\n 16 = Command_Blank\n 17 = Command_Jam\n 18 = Command_Field\nEnd\n\
        CommandSet BaseSet\n 1 = Command_Leaflet\n 2 = Command_Pulse\n 3 = Command_Shy\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Carpet\n Command = SPECIAL_POWER\n SpecialPower = Carpet\nEnd\n\
        CommandButton Command_Cutter\n Command = SPECIAL_POWER\n SpecialPower = Cutter\nEnd\n\
        CommandButton Command_Para\n Command = SPECIAL_POWER\n SpecialPower = Para\nEnd\n\
        CommandButton Command_Above\n Command = SPECIAL_POWER\n SpecialPower = Above\nEnd\n\
        CommandButton Command_Levels\n Command = SPECIAL_POWER\n SpecialPower = Levels\nEnd\n\
        CommandButton Command_Leveled\n Command = SPECIAL_POWER\n SpecialPower = Leveled\nEnd\n\
        CommandButton Command_Mixed\n Command = SPECIAL_POWER\n SpecialPower = Mixed\nEnd\n\
        CommandButton Command_Grounded\n Command = SPECIAL_POWER\n SpecialPower = Grounded\nEnd\n\
        CommandButton Command_Lone\n Command = SPECIAL_POWER\n SpecialPower = Lone\nEnd\n\
        CommandButton Command_Daisy\n Command = SPECIAL_POWER\n SpecialPower = Daisy\nEnd\n\
        CommandButton Command_Fizzle\n Command = SPECIAL_POWER\n SpecialPower = Fizzle\nEnd\n\
        CommandButton Command_Drift\n Command = SPECIAL_POWER\n SpecialPower = Drift\nEnd\n\
        CommandButton Command_Boxed\n Command = SPECIAL_POWER\n SpecialPower = Boxed\nEnd\n\
        CommandButton Command_Hog\n Command = SPECIAL_POWER\n SpecialPower = Hog\nEnd\n\
        CommandButton Command_Uneven\n Command = SPECIAL_POWER\n SpecialPower = Uneven\nEnd\n\
        CommandButton Command_Blank\n Command = SPECIAL_POWER\n SpecialPower = Blank\nEnd\n\
        CommandButton Command_Jam\n Command = SPECIAL_POWER\n SpecialPower = Jam\nEnd\n\
        CommandButton Command_Field\n Command = SPECIAL_POWER\n SpecialPower = Field\nEnd\n\
        CommandButton Command_Leaflet\n Command = SPECIAL_POWER\n SpecialPower = Leaflet\nEnd\n\
        CommandButton Command_Pulse\n Command = SPECIAL_POWER\n SpecialPower = Pulse\nEnd\n\
        CommandButton Command_Shy\n Command = SPECIAL_POWER\n SpecialPower = Shy\nEnd\n";
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]))
    };
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    rules.game_data.gravity = -64.0;
    rules.creation_lists.read(LISTS.as_bytes()).unwrap();
    rules.weapons.read(WEAPONS.as_bytes()).unwrap();
    rules.powers.read(POWERS.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    (rules.templates)
        .read(b"PlayerTemplate FactionAmerica\n Side = America\n PlayableSide = Yes\nEnd\n")
        .unwrap();
    let mut names = ImportNames::default();
    for object in ["Base", "Center", "Zone"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let mut names = names.into_production();
    let mut stores = Stores::default();
    let cx = ProductionCx {
        rules: &rules,
        names: &mut names,
        stores: &mut stores,
    };
    let import = ProductionImport::of(cx, &BTreeSet::new()).unwrap();
    let carpet = PowerNames::of("Carpet").unwrap();
    let levels = PowerNames::of("Levels").unwrap();
    let daisy = PowerNames::of("Daisy").unwrap();
    let para = PowerNames::of("Para").unwrap();
    let drift = PowerNames::of("Drift").unwrap();
    let hog = PowerNames::of("Hog").unwrap();
    let drop = ImportName::latin("Carpet").id("drop").unwrap();
    assert_eq!(
        stores.additions.commands(&TypeName::named("center")),
        [
            carpet.id.clone(),
            para.id.clone(),
            levels.id.clone(),
            daisy.id,
            drift.id,
            hog.id.clone(),
            PowerNames::of("Field").unwrap().id,
        ]
    );
    assert_eq!(
        stores.additions.commands(&TypeName::named("base")),
        [
            PowerNames::of("Leaflet").unwrap().id,
            PowerNames::of("Pulse").unwrap().id,
        ]
    );
    let ms = |ms: i64| Number::from(ms);
    let run = StrikeRun {
        unit_type: declared("bomber"),
        edge: RunEdge::NearSource,
        lead: Num::int(600),
        formation: StrikeFormation {
            count: NonZeroU8::new(3).unwrap(),
            spacing: Num::int(35),
            converge: Num::ONE / Num::int(2),
            scatter: Num::int(100),
        },
        drops: Some(StrikeDrops {
            action: drop.clone(),
            count: Number::from(15),
            every_ms: ms(300),
            door_ms: Some(ms(500)),
            reach: Num::int(400),
            early: Num::int(50),
            tries: Number::from(2),
            ends: RunEnd::Vanishes,
        }),
        dive: None,
        orbit: None,
        delay_ms_max: Some(ms(3000)),
        open: None,
    };
    let shared = PowerReload {
        reload_ms: 150_000,
        holder: CooldownHolder::Player,
        public: false,
    };
    let expected = ImportedAction {
        keys: shared.keys(Some(carpet.when()), &text_id("action-power-carpet")),
        made: MadeSection::Strike(PowerStrike::new(vec![run.clone()], Vec::new())),
    };
    assert_eq!(import.actions[&carpet.id], expected);
    // Levels sends Carpet's run, or, while its caster holds the tag of `SCIENCE_Carpet3`, Heavy's
    // lone bombers, each in from the edge of a delivery distance of 0, of no door delay, its
    // drop of its own: 2 bombs every 0 ms and 4 alike, within 0 m, trying once, then flying off.
    let lone = |drop: &str, count: i64| StrikeRun {
        unit_type: declared("bomber"),
        edge: RunEdge::NearSource,
        lead: Num::ZERO,
        formation: StrikeFormation {
            count: NonZeroU8::MIN,
            spacing: Num::int(25),
            converge: Num::ZERO,
            scatter: Num::ZERO,
        },
        drops: Some(StrikeDrops {
            action: declared(drop),
            count: Number::from(count),
            every_ms: ms(0),
            door_ms: Some(ms(500)),
            reach: Num::ZERO,
            early: Num::ZERO,
            tries: Number::from(1),
            ends: RunEnd::FliesOff,
        }),
        dive: None,
        orbit: None,
        delay_ms_max: None,
        open: None,
    };
    let heavy = PowerLevel {
        tag: declared("science_carpet3"),
        then: vec![lone("drop_heavy", 2), lone("drop2_heavy", 4)],
    };
    let strike = PowerStrike::new(vec![run], vec![heavy]);
    assert_eq!(import.actions[&levels.id].made, MadeSection::Strike(strike));
    let table = Toml::write(&import.actions[&levels.id].table());
    for line in [
        "[[on_resolve]]\nto = \"source\"",
        "[[on_resolve.first]]\nwhen = \"all:science_carpet3\"",
        "action = \"drop2_heavy\"",
        "[on_resolve.first.then.run]\ndelay_ms_max = 3000",
    ] {
        assert!(table.contains(line), "{line} of {table}");
    }
    assert_eq!(
        import.powers.modifiers[&declared("science_carpet3")].tags,
        [declared("science_carpet3")]
    );
    assert!(import.sciences.contains("SCIENCE_Carpet3"));
    assert!(!import.sciences.contains("SCIENCE_Carpet2"));
    for (drop, bomb) in [("drop_heavy", "smart"), ("drop2_heavy", "bomb")] {
        let made = MadeSection::Drop(StrikeDrop {
            bomb: declared(bomb),
        });
        assert_eq!(import.actions[&declared(drop)].made, made);
    }
    let table = Toml::write(&import.actions[&carpet.id].table());
    for line in [
        "targeting = \"point\"",
        "range = \"global\"",
        "when = \"all:power_carpet\"",
        "[on_resolve.run]\ndelay_ms_max = 3000\nlead = \"600\"\nunit_type = \"bomber\"",
        "[on_resolve.run.drops]\naction = \"drop_carpet\"",
        "ends = \"vanishes\"",
    ] {
        assert!(table.contains(line), "{line} of {table}");
    }
    // Its drop delivers a bomb of its own type, which falls from rest toward 64 ÷ 1 = 64 m a
    // second under the game's gravity of 64, until it is below 1 m, or below the top of a
    // structure it meets, as it counts structures, hitting nothing; with no drag of the air
    // when a drop asks.
    let dropped = ImportedAction {
        keys: ActionKeys::new(Targeting::Point),
        made: MadeSection::Drop(StrikeDrop {
            bomb: declared("bomb"),
        }),
    };
    assert_eq!(import.actions[&drop], dropped);
    let table = Toml::write(&import.actions[&drop].table());
    for line in ["kind = \"drop\"", "[delivery]\nprojectile = \"bomb\""] {
        assert!(table.contains(line), "{line} of {table}");
    }
    let fall = FreeFallData::new(Num::int(64), Num::ONE).unwrap();
    let fall = fall.over(rules.names.structures.clone());
    let flight_of = |fall| {
        ProjectileData::new(
            Num::int(64),
            Num::ZERO,
            ProjectileHits::Nothing,
            ProjectileFlightData::Fall(fall),
        )
        .unwrap()
    };
    let flight = flight_of(fall.clone());
    let object = rules.objects.named("Bomb").unwrap();
    assert_eq!(
        StrikeDrop::fall(object, &rules, FallDrag::Air),
        Ok(flight.clone())
    );
    assert_eq!(
        StrikeDrop::fall(object, &rules, FallDrag::None),
        Ok(flight_of(fall.drag(FallDrag::None)))
    );
    let bomb_type = names.imported(&TypeName::named("bomb"));
    assert_eq!(
        bomb_type,
        &ImportedType::projectile(flight, object, &rules).unwrap()
    );
    assert!(bomb_type.life().is_some());
    // Daisy's shell dies with an action of no target, of every death, that delivers its gas of
    // its own falling type from where it died; the gas fires as it dies.
    let gas = ImportedAction {
        keys: ActionKeys::new(Targeting::None),
        made: MadeSection::Gas(StrikeGas {
            gas: declared("gas"),
        }),
    };
    let death = declared("death_explode");
    assert_eq!(import.actions[&death], gas);
    let table = Toml::write(&import.actions[&death].table());
    for line in [
        "kind = \"death\"",
        "targeting = \"none\"",
        "[delivery]\nprojectile = \"gas\"",
    ] {
        assert!(table.contains(line), "{line} of {table}");
    }
    assert!(!table.contains("deaths"), "{table}");
    let shell = stores
        .additions
        .iter()
        .find(|(name, _)| **name == TypeName::named("shell"));
    assert_eq!(shell.unwrap().1.deaths, [death]);
    let object = rules.objects.named("Gas").unwrap();
    let fall = StrikeDrop::fall(object, &rules, FallDrag::Air).unwrap();
    assert_eq!(
        names.imported(&TypeName::named("gas")),
        &ImportedType::projectile(fall, object, &rules).unwrap()
    );
    let drop_daisy = MadeSection::Drop(StrikeDrop {
        bomb: declared("shell"),
    });
    assert_eq!(import.actions[&declared("drop_daisy")].made, drop_daisy);
    // Field's cluster dies with an action of no target that lays its mines where it died: one
    // at its center, ringed by mines 2 × 30 = 60 m apart out to 80 m, none within 30 × 0.33 m of
    // a structure; its mine's scoot is lost.
    let death = declared("death_cluster");
    let table = Toml::write(&import.actions[&death].table());
    for line in [
        "kind = \"death\"",
        "targeting = \"none\"",
        "[[on_resolve]]\nto = \"source\"",
        "[on_resolve.spawn]\nunit_type = \"mine\"",
        "[on_resolve.spawn.border]\ncentered = true\nreach = \"80\"\nspacing = \"60\"",
    ] {
        assert!(table.contains(line), "{line} of {table}");
    }
    assert!(!table.contains("tethered"), "{table}");
    let cluster = (stores.additions.iter()).find(|(name, _)| **name == TypeName::named("cluster"));
    assert_eq!(cluster.unwrap().1.deaths, [death]);
    // Leaflet's container dies with an action of no target that lands, where it died, the area
    // of the object the import makes of its leaflets: it reaches its enemies' infantry and
    // vehicles within 110 m at once, and disables each by `emp` for 20000 ms. Pulse's bomb lands
    // its spheroid's: it reaches any vehicle or unit whose spawns are its weapons, of no
    // structure, or faction structure, within the default 200 m 300 ms after it lands, and lasts
    // 3000 ms; it kills each aircraft in the air of no `emp_hardened`, spares each other in the
    // air, and disables every other by `emp` for 30000 ms.
    let leaflets = declared("death_leaflets");
    let table = Toml::write(&import.actions[&leaflets].table());
    for line in [
        "kind = \"death\"",
        "targeting = \"none\"",
        "[[on_resolve]]\nto = \"source\"",
        "[on_resolve.land]\narea = \"leafletsleaflets\"",
        "[on_resolve.land.on_hit.modifier]\nduration_ms = 20000\nid = \"emp\"",
    ] {
        assert!(table.contains(line), "{line} of {table}");
    }
    assert!(!table.contains("first"), "{table}");
    let pulse = declared("death_spheroids");
    let table = Toml::write(&import.actions[&pulse].table());
    for line in [
        "kind = \"death\"",
        "[[on_resolve]]\nto = \"source\"",
        "[on_resolve.land]\narea = \"spheroid\"",
        "[[on_resolve.land.on_hit.first]]\nwhen = \"all:aircraft:air_target:!emp_hardened\"",
        "[on_resolve.land.on_hit.first.then.kill]",
        "[[on_resolve.land.on_hit.first]]\nthen = []\nwhen = \"all:aircraft:air_target\"",
        "[on_resolve.land.on_hit.first.then.modifier]\nduration_ms = 30000\nid = \"emp\"",
    ] {
        assert!(table.contains(line), "{line} of {table}");
    }
    let deaths = |unit: &str| {
        let added = stores.additions.iter();
        let mut added = added.filter(|(name, _)| **name == TypeName::named(unit));
        added.next().map(|(_, added)| added.deaths.clone())
    };
    assert_eq!(deaths("leaflets"), Some(vec![leaflets]));
    assert_eq!(deaths("pulse"), Some(vec![pulse]));
    let affects = |filters: &[&str]| {
        let filters = filters
            .iter()
            .map(|filter| FilterData::parse(filter).unwrap());
        AnyOf::new(filters.collect())
    };
    let leaflet_area = AreaWrite {
        radius: Num::int(110),
        delay_ms: 0,
        duration_ms: 0,
        affects: affects(&["hostiles:infantry", "hostiles:vehicle"]),
    };
    let pulse_area = AreaWrite {
        radius: Num::int(200),
        delay_ms: 300,
        duration_ms: 3000,
        affects: affects(&[
            "all:vehicle:!structure",
            "all:spawns_are_the_weapons:!structure",
            "all:faction_structure",
        ]),
    };
    let areas: Vec<(&str, &AreaWrite)> = (stores.additions.iter())
        .filter_map(|(name, added)| Some((name.as_str(), added.area.as_ref()?)))
        .collect();
    assert_eq!(
        areas,
        [
            ("leafletsleaflets", &leaflet_area),
            ("spheroid", &pulse_area)
        ]
    );
    let emp = stores
        .modifiers
        .iter()
        .find(|(name, _)| name.as_str() == "emp");
    assert_eq!(
        emp.map(|(_, modifier)| modifier.clone()),
        Some(ImportedModifier::tagged(&rules.names.disabled))
    );
    // Para's drop spawns each trooper inside a chute where its bomber is, which sinks to the
    // point the drop reached; Drift's, inside a canopy, which sinks straight down.
    let paradrop = |parachute: &str, directly| {
        MadeSection::Paradrop(StrikeParadrop {
            rider: declared("trooper"),
            parachute: declared(parachute),
            directly,
        })
    };
    let drop_para = declared("drop_para");
    assert_eq!(import.actions[&drop_para].made, paradrop("chute", true));
    assert_eq!(
        import.actions[&declared("drop_drift")].made,
        paradrop("canopy", false)
    );
    let table = Toml::write(&import.actions[&drop_para].table());
    for line in [
        "kind = \"drop\"",
        "targeting = \"point\"",
        "[[on_resolve]]\nto = \"source\"",
        "[on_resolve.spawn]\nunit_type = \"trooper\"",
        "[on_resolve.spawn.inside]\nto_reached = true\nunit_type = \"chute\"",
    ] {
        assert!(table.contains(line), "{line} of {table}");
    }
    assert!(!table.contains("delivery"), "{table}");
    // Para's run aims at ground its troopers may stand on within 500 m.
    let table = Toml::write(&import.actions[&para.id].table());
    let open = "[on_resolve.run.open]\nunit_type = \"trooper\"\nwithin = \"500\"";
    assert!(table.contains(open), "{table}");
    // Hog's lone bomber enters at the corner farthest from its aim and drops 6 ÷ 2 = 3 times;
    // each drop fires 2 rockets of their own type, flying as a shell, toward the drop's point,
    // where each sets off the missile's weapon as an attack of its own. It dives from 500 m of
    // its target to 300, strafing with the Vulcan of its set of no condition, not the missile of
    // its upgrade's, every 60 ms, 2 frames, 66 ms, a strafe walking 100 × (1 − 0.33) = 67 m.
    let hog_run = StrikeRun {
        edge: RunEdge::FarFromTarget,
        dive: Some(StrikeDive {
            start: Num::int(500),
            end: Num::int(300),
            strafe: Some(StrikeStrafe {
                action: declared("strafe_hog"),
                every_ms: ms(66),
                length: Num::int(67),
            }),
        }),
        ..lone("drop_hog", 3)
    };
    let hog_strike = PowerStrike::new(vec![hog_run], Vec::new());
    assert_eq!(
        import.actions[&hog.id].made,
        MadeSection::Strike(hog_strike)
    );
    let table = Toml::write(&import.actions[&hog.id].table());
    assert!(table.contains("edge = \"far_from_target\""), "{table}");
    let dive = "[on_resolve.run.dive]\nend = \"300\"\nstart = \"500\"\n\n\
                [on_resolve.run.dive.strafe]\naction = \"strafe_hog\"\nevery_ms = 66\nlength = \"67\"";
    assert!(table.contains(dive), "{table}");
    // Its strafe sets off the Vulcan's attack at its point.
    let vulcan = CombatImport::payload_id("Vulcan", &rules).unwrap();
    assert_eq!(vulcan, declared("weapon_vulcan_payload"));
    let shot = MadeSection::Strafe(StrafeShot {
        weapon: vulcan,
        payload: "Vulcan".to_owned(),
    });
    let strafe_hog = declared("strafe_hog");
    assert_eq!(import.actions[&strafe_hog].made, shot);
    let table = Toml::write(&import.actions[&strafe_hog].table());
    for line in [
        "kind = \"drop\"",
        "targeting = \"point\"",
        "[[on_resolve]]\n\n[on_resolve.detonate]\nweapon = \"weapon_vulcan_payload\"",
    ] {
        assert!(table.contains(line), "{line} of {table}");
    }
    let payload = CombatImport::payload_id("HogMissile", &rules).unwrap();
    assert_eq!(payload, declared("weapon_hogmissile_payload"));
    let missile = MadeSection::Missile(StrikeMissile {
        missile: declared("rocket"),
        count: NonZeroU8::new(2).unwrap(),
        weapon: payload,
        payload: "HogMissile".to_owned(),
    });
    let drop_hog = declared("drop_hog");
    assert_eq!(import.actions[&drop_hog].made, missile);
    let detonated = import.detonations();
    assert_eq!(detonated.payloads, BTreeSet::from(["HogMissile", "Vulcan"]));
    assert_eq!(detonated.shells, BTreeSet::new());
    let table = Toml::write(&import.actions[&drop_hog].table());
    for line in [
        "kind = \"drop\"",
        "targeting = \"point\"",
        "[delivery]\ncount = 2\nprojectile = \"rocket\"",
        "[[on_end]]\n\n[on_end.detonate]\nweapon = \"weapon_hogmissile_payload\"",
    ] {
        assert!(table.contains(line), "{line} of {table}");
    }
    // The zone holds, once built, a modifier of each list it converts, which casts its interval
    // action at it each 120000 ms, 3600 frames, or 3000 ms, 90 frames: Para's or Drift's run,
    // from the edge nearest it to it; America's while its player holds America's modifier.
    let built = Some(rules.names.built.clone());
    let entry = |modifier: &str| UpgradeData {
        triggers: Vec::new(),
        all: false,
        sources: NonZeroU32::MIN,
        conflicts: Vec::new(),
        when: built.clone(),
        below: None,
        stays: false,
        modifier: declared(modifier),
    };
    let zone = stores.additions.get(&TypeName::named("zone")).unwrap();
    let entries = zone.upgrades.clone().unwrap().0;
    let america = UpgradeData {
        triggers: vec![declared("faction_america")],
        ..entry("deliver6_america_zone")
    };
    assert_eq!(
        entries,
        [entry("deliver_zone"), entry("deliver2_zone"), america]
    );
    let modifiers = stores.modifiers.iter();
    let modifiers: Vec<_> = modifiers
        .filter(|(name, _)| name.as_str().starts_with("deliver"))
        .map(|(name, modifier)| (name.as_str(), modifier.clone()))
        .collect();
    let every = |ms: i64, action: &str| ImportedModifier {
        interval_ms: Some(Number::from(ms)),
        interval_action: Some(declared(action)),
        ..ImportedModifier::default()
    };
    assert_eq!(
        modifiers,
        [
            ("deliver2_zone", every(3000, "deliver_drift")),
            ("deliver6_america_zone", every(120_000, "deliver_para")),
            ("deliver_zone", every(120_000, "deliver_para")),
        ]
    );
    for (action, drop, count) in [
        ("deliver_para", "drop_para", 5),
        ("deliver_drift", "drop_drift", 2),
    ] {
        let runs = vec![lone(drop, count)];
        let made = MadeSection::Zone(ZoneDrop { runs });
        assert_eq!(import.actions[&declared(action)].made, made);
    }
    let table = Toml::write(&import.actions[&declared("deliver_para")].table());
    for line in [
        "kind = \"interval\"",
        "targeting = \"all\"",
        "[[on_resolve]]\n\n[on_resolve.run]\nlead = \"0\"\nunit_type = \"bomber\"",
        "action = \"drop_para\"",
    ] {
        assert!(table.contains(line), "{line} of {table}");
    }
    assert!(!table.contains("edge"), "{table}");
    // The science's perk gives the power's tag; the bomber flies, the bomb falls, and the dud of
    // the dropped power is no type.
    assert_eq!(
        import.powers.modifiers[&declared("science_carpet")].tags,
        std::slice::from_ref(&carpet.id)
    );
    assert!(import.sciences.contains("SCIENCE_Carpet"));
    let types: Vec<String> = names
        .typed_objects()
        .into_iter()
        .map(|named| named.name.to_string())
        .collect();
    assert_eq!(
        types,
        [
            "base",
            "bomb",
            "bomber",
            "canopy",
            "center",
            "chute",
            "cluster",
            "gas",
            "leaflets",
            "leafletsleaflets",
            "mine",
            "pulse",
            "rocket",
            "shell",
            "smart",
            "spheroid",
            "trooper",
            "zone"
        ]
    );
    let dropped = stores.losses.dropped(|loss| match loss {
        ImportLoss::Power(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Command_Leaflet", PowerDropCause::DisableReach),
            ("Command_Pulse", PowerDropCause::DisableReach),
            ("Command_Shy", PowerDropCause::Bomb),
            ("Command_Carpet", PowerDropCause::DropScatter),
            ("Command_Carpet", PowerDropCause::OpenAim),
            ("Command_Cutter", PowerDropCause::Bomb),
            ("Command_Para", PowerDropCause::FreeFall),
            ("Command_Above", PowerDropCause::NotAtLocation),
            ("Command_Levels", PowerDropCause::DropScatter),
            ("Command_Levels", PowerDropCause::Start),
            ("Command_Levels", PowerDropCause::BombHoming),
            ("Command_Mixed", PowerDropCause::NoDelivery),
            ("Command_Grounded", PowerDropCause::Transport),
            ("Command_Lone", PowerDropCause::StrikeNumber),
            ("Command_Leveled", PowerDropCause::NoDelivery),
            ("Command_Daisy", PowerDropCause::Debris),
            ("Command_Fizzle", PowerDropCause::Bomb),
            ("Command_Drift", PowerDropCause::Drift),
            ("Command_Boxed", PowerDropCause::Payload),
            ("Command_Hog", PowerDropCause::Bones),
            ("Command_Hog", PowerDropCause::Inherited),
            ("Command_Hog", PowerDropCause::StrafeEffect),
            ("Command_Uneven", PowerDropCause::StrikeNumber),
            ("Command_Blank", PowerDropCause::Missile),
            ("Command_Jam", PowerDropCause::Strafe),
            ("Command_Field", PowerDropCause::MineScoot),
            ("Zone", PowerDropCause::FreeFall),
            ("Zone", PowerDropCause::Drift),
            ("Zone", PowerDropCause::Transport),
        ]
    );
    let dropped = stores.losses.dropped(|loss| match loss {
        ImportLoss::Supply(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Zone", SupplyDropCause::OverTimeDisabled),
            ("Zone", SupplyDropCause::OverTimeSpread),
            ("Zone", SupplyDropCause::ObjectsOverTime),
            ("Zone", SupplyDropCause::OverTimeCapture),
            ("Zone", SupplyDropCause::BadNumber),
        ]
    );
}

#[test]
fn a_gunship_power_is_a_cast_of_a_run_that_orbits_and_fires_its_howitzers_shell() {
    // Spectre's deployments, in their order: at `SCIENCE_Spectre2` Gunship2, else of the power's
    // own science Gunship, each alone from the edge its deployment names, of no lead, as the
    // deployment's orbit radius is 0 (09-zero-hour.md, The Spectre Gunship is a run that orbits).
    // Gunship circles 250 m out, led by its slope of 0.9 held to 0.8, for 20000 ms; its mark goes
    // up to 200 − 25 = 175 m from its target, its look every 300 ms, 9 frames, sees 25 m about it,
    // past 0.75 × 250 = 187.5 m from it, its shot walks 20 m a frame, 600 m a second, and its
    // howitzer fires after 400 ms, 12 frames, within its spread of 20.7 cut to 20 m. Gunship2
    // looks every 10 frames by default, 333 ms. The howitzer's drop flies its weapon's shell,
    // which sets the weapon off where it ends; Burst's weapon, of no projectile, goes off at its
    // point. A gunship near the target, a gunship of no gattling and a gunship of another
    // power's update drop, and the gunships' leftovers are lost.
    const OBJECTS: &str = "\
        Object Center\n CommandSet = CenterSet\n\
         Behavior = SpectreGunshipDeploymentUpdate M1\n  SpecialPowerTemplate = Spectre\n\
          RequiredScience = SCIENCE_Spectre2\n  GunshipTemplateName = Gunship2\n End\n\
         Behavior = SpectreGunshipDeploymentUpdate M2\n  SpecialPowerTemplate = Spectre\n\
          RequiredScience = SCIENCE_Spectre\n  GunshipTemplateName = Gunship\n\
          CreateLocation = CREATE_AT_EDGE_NEAR_SOURCE\n End\n\
         Behavior = SpectreGunshipDeploymentUpdate M3\n  SpecialPowerTemplate = Near\n\
          GunshipTemplateName = Gunship\n  CreateLocation = CREATE_AT_EDGE_NEAR_TARGET\n End\n\
         Behavior = SpectreGunshipDeploymentUpdate M4\n  SpecialPowerTemplate = Bare\n\
          GunshipTemplateName = Bare\n End\n\
         Behavior = SpectreGunshipDeploymentUpdate M5\n  SpecialPowerTemplate = Other\n\
          GunshipTemplateName = Gunship\n End\n\
         Behavior = SpectreGunshipDeploymentUpdate M6\n  SpecialPowerTemplate = Burst\n\
          GunshipTemplateName = Burster\n End\n\
        End\n\
        Object Gunship\n KindOf = VEHICLE AIRCRAFT\n Locomotor = SET_NORMAL RaptorWings\n\
         Behavior = SpectreGunshipUpdate M1\n  SpecialPowerTemplate = Spectre\n\
          GattlingTemplateName = Gattling\n  HowitzerWeaponTemplate = Howitzer\n\
          RandomOffsetForHowitzer = 20.7\n  TargetingReticleRadius = 25\n\
          OrbitInsertionSlope = 0.9\n  GunshipOrbitRadius = 250\n  HowitzerFiringRate = 300\n\
          HowitzerFollowLag = 400\n  StrafingIncrement = 20\n  AttackAreaRadius = 200\n\
          OrbitTime = 20000\n End\n\
         Behavior = TransportContain M2\n  Slots = 1\n End\nEnd\n\
        Object Gunship2\n KindOf = VEHICLE AIRCRAFT\n Locomotor = SET_NORMAL RaptorWings\n\
         Behavior = SpectreGunshipUpdate M1\n  SpecialPowerTemplate = Spectre\n\
          GattlingTemplateName = Gattling\n  HowitzerWeaponTemplate = Howitzer\n\
          OrbitTime = 30000\n End\n\
         Behavior = TransportContain M2\n  Slots = 1\n End\nEnd\n\
        Object Bare\n KindOf = VEHICLE AIRCRAFT\n Locomotor = SET_NORMAL RaptorWings\n\
         Behavior = SpectreGunshipUpdate M1\n  SpecialPowerTemplate = Bare\n End\n\
         Behavior = TransportContain M2\n  Slots = 1\n End\nEnd\n\
        Object Burster\n KindOf = VEHICLE AIRCRAFT\n Locomotor = SET_NORMAL RaptorWings\n\
         Behavior = SpectreGunshipUpdate M1\n  SpecialPowerTemplate = Burst\n\
          GattlingTemplateName = Gattling\n  HowitzerWeaponTemplate = Blast\n End\n\
         Behavior = TransportContain M2\n  Slots = 1\n End\nEnd\n\
        Object Gattling\n KindOf = PORTABLE_STRUCTURE\nEnd\n\
        Object HowitzerShell\n KindOf = PROJECTILE\n Behavior = DumbProjectileBehavior M1\n End\n\
        End\n";
    const WEAPONS: &str = "Weapon Howitzer\n PrimaryDamage = 80.0\n PrimaryDamageRadius = 25.0\n\
         AttackRange = 2222.0\n WeaponSpeed = 999.0\n ProjectileObject = HowitzerShell\nEnd\n\
        Weapon Blast\n PrimaryDamage = 50.0\n PrimaryDamageRadius = 10.0\n\
         AttackRange = 2222.0\nEnd\n";
    const POWERS: &str = "\
        SpecialPower Spectre\n ReloadTime = 240000\n RequiredScience = SCIENCE_Spectre\nEnd\n\
        SpecialPower Near\n ReloadTime = 1000\n RequiredScience = SCIENCE_Near\nEnd\n\
        SpecialPower Bare\n ReloadTime = 1000\n RequiredScience = SCIENCE_Bare\nEnd\n\
        SpecialPower Other\n ReloadTime = 1000\n RequiredScience = SCIENCE_Other\nEnd\n\
        SpecialPower Burst\n ReloadTime = 1000\n RequiredScience = SCIENCE_Burst\nEnd\n";
    const SETS: &str = "CommandSet CenterSet\n 1 = Command_Spectre\n 2 = Command_Near\n\
         3 = Command_Bare\n 4 = Command_Other\n 5 = Command_Burst\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Spectre\n Command = SPECIAL_POWER\n SpecialPower = Spectre\nEnd\n\
        CommandButton Command_Near\n Command = SPECIAL_POWER\n SpecialPower = Near\nEnd\n\
        CommandButton Command_Bare\n Command = SPECIAL_POWER\n SpecialPower = Bare\nEnd\n\
        CommandButton Command_Other\n Command = SPECIAL_POWER\n SpecialPower = Other\nEnd\n\
        CommandButton Command_Burst\n Command = SPECIAL_POWER\n SpecialPower = Burst\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    rules.game_data.gravity = -64.0;
    rules.weapons.read(WEAPONS.as_bytes()).unwrap();
    rules.powers.read(POWERS.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    let center = rules.objects.named("Center").unwrap();
    names.unit_type(center, &rules).unwrap();
    let mut names = names.into_production();
    let mut stores = Stores::default();
    let cx = ProductionCx {
        rules: &rules,
        names: &mut names,
        stores: &mut stores,
    };
    let import = ProductionImport::of(cx, &BTreeSet::new()).unwrap();
    let dropped = stores.losses.dropped(|loss| match loss {
        ImportLoss::Power(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Command_Spectre", PowerDropCause::GunshipLeftovers),
            ("Command_Near", PowerDropCause::NotAtLocation),
            ("Command_Bare", PowerDropCause::Gunship),
            ("Command_Other", PowerDropCause::Gunship),
            ("Command_Burst", PowerDropCause::GunshipLeftovers),
        ]
    );
    let spectre = PowerNames::of("Spectre").unwrap();
    let burst = PowerNames::of("Burst").unwrap();
    assert_eq!(
        stores.additions.commands(&TypeName::named("center")),
        [spectre.id.clone(), burst.id]
    );
    let ms = |ms: i64| Number::from(ms);
    let shell = declared("shell_howitzer");
    let fire = StrikeFire {
        reach: Num::int(175),
        sight: Num::int(25),
        clear: Num::int(375) / Num::int(2),
        every_ms: ms(300),
        speed: Num::int(600),
        lag_ms: ms(400),
        second: Some(StrikeSecond {
            action: shell.clone(),
            spread: Num::int(20),
        }),
    };
    let lead = game_float::to_num(0.8).unwrap();
    let run = |unit: &str, edge: RunEdge, orbit: StrikeOrbit| StrikeRun {
        unit_type: declared(unit),
        edge,
        lead: Num::ZERO,
        formation: StrikeFormation {
            count: NonZeroU8::MIN,
            spacing: Num::ZERO,
            converge: Num::ZERO,
            scatter: Num::ZERO,
        },
        drops: None,
        dive: None,
        orbit: Some(orbit),
        delay_ms_max: None,
        open: None,
    };
    let own = StrikeOrbit {
        radius: Num::int(250),
        lead,
        time_ms: ms(20000),
        fire: fire.clone(),
    };
    let level = StrikeOrbit {
        time_ms: ms(30000),
        fire: StrikeFire {
            every_ms: ms(333),
            lag_ms: ms(0),
            ..fire
        },
        lead: game_float::to_num(0.7).unwrap(),
        ..own
    };
    let strike = PowerStrike::new(
        vec![run("gunship", RunEdge::NearSource, own)],
        vec![PowerLevel {
            tag: declared("science_spectre2"),
            then: vec![run("gunship2", RunEdge::FarFromTarget, level)],
        }],
    );
    assert_eq!(
        import.actions[&spectre.id].made,
        MadeSection::Strike(strike)
    );
    let shelled = StrikeMissile {
        missile: declared("howitzershell"),
        count: NonZeroU8::MIN,
        weapon: declared("weapon_howitzer_payload"),
        payload: "Howitzer".to_owned(),
    };
    assert_eq!(import.actions[&shell].made, MadeSection::Shell(shelled));
    let blast = MadeSection::Strafe(StrafeShot {
        weapon: declared("weapon_blast_payload"),
        payload: "Blast".to_owned(),
    });
    assert_eq!(import.actions[&declared("shell_blast")].made, blast);
    let detonated = import.detonations();
    assert_eq!(detonated.payloads, BTreeSet::from(["Blast"]));
    assert_eq!(detonated.shells, BTreeSet::from(["Howitzer"]));
}

#[test]
fn a_hole_rebuilds_its_building_by_its_worker_or_the_one_type_that_builds_it() {
    // Three workers, each a dozer: the first builds the barracks, the second the shed and the
    // mill, the third the mill and the hut; and a tower, no dozer, whose set builds the shed too.
    // Each building leaves a hole, the reskin of one hole of the first worker and of 20,000 ms,
    // but the hut's, of a hole of the module's defaults.
    const OBJECTS: &str = "\
        Object Hole\n Body = StructureBody B\n  MaxHealth = 10\n  InitialHealth = 10\n End\n\
         Behavior = RebuildHoleBehavior R\n  WorkerObjectName = Worker\n\
          WorkerRespawnDelay = 20000\n End\nEnd\n\
        Object Bare\n Body = StructureBody B\n  MaxHealth = 10\n  InitialHealth = 10\n End\n\
         Behavior = RebuildHoleBehavior R\n End\nEnd\n\
        Object Worker\n CommandSet = WorkerSet\n Behavior = DozerAIUpdate A\n End\nEnd\n\
        Object Hand\n CommandSet = HandSet\n Behavior = DozerAIUpdate A\n End\nEnd\n\
        Object Smith\n CommandSet = SmithSet\n Behavior = DozerAIUpdate A\n End\nEnd\n\
        Object Tower\n CommandSet = TowerSet\nEnd\n\
        Object Barracks\n BuildCost = 500\n BuildTime = 5.0\n\
         Body = StructureBody B\n  MaxHealth = 10\n  InitialHealth = 10\n End\n\
         KindOf = STRUCTURE\n Geometry = BOX\n GeometryMajorRadius = 10\n\
         GeometryMinorRadius = 10\n GeometryHeight = 10\n GeometryIsSmall = No\n\
         Behavior = RebuildHoleExposeDie E\n  HoleName = Hole\n  HoleMaxHealth = 500\n End\nEnd\n\
        Object Shed\n BuildCost = 500\n BuildTime = 5.0\n\
         Body = StructureBody B\n  MaxHealth = 10\n  InitialHealth = 10\n End\n\
         KindOf = STRUCTURE\n Geometry = BOX\n GeometryMajorRadius = 10\n\
         GeometryMinorRadius = 10\n GeometryHeight = 10\n GeometryIsSmall = No\n\
         Behavior = RebuildHoleExposeDie E\n  HoleName = Hole\n  HoleMaxHealth = 500\n End\nEnd\n\
        Object Mill\n BuildCost = 500\n BuildTime = 5.0\n\
         Body = StructureBody B\n  MaxHealth = 10\n  InitialHealth = 10\n End\n\
         KindOf = STRUCTURE\n Geometry = BOX\n GeometryMajorRadius = 10\n\
         GeometryMinorRadius = 10\n GeometryHeight = 10\n GeometryIsSmall = No\n\
         Behavior = RebuildHoleExposeDie E\n  HoleName = Hole\n  HoleMaxHealth = 500\n End\nEnd\n\
        Object Hut\n BuildCost = 500\n BuildTime = 5.0\n\
         Body = StructureBody B\n  MaxHealth = 10\n  InitialHealth = 10\n End\n\
         KindOf = STRUCTURE\n Geometry = BOX\n GeometryMajorRadius = 10\n\
         GeometryMinorRadius = 10\n GeometryHeight = 10\n GeometryIsSmall = No\n\
         Behavior = RebuildHoleExposeDie E\n  HoleName = Bare\n  HoleMaxHealth = 500\n End\nEnd\n";
    const SETS: &str = "CommandSet WorkerSet\n 1 = Command_Barracks\nEnd\n\
                        CommandSet HandSet\n 1 = Command_Shed\n 2 = Command_Mill\nEnd\n\
                        CommandSet SmithSet\n 1 = Command_Mill\n 2 = Command_Hut\nEnd\n\
                        CommandSet TowerSet\n 1 = Command_Shed\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Barracks\n Command = DOZER_CONSTRUCT\n Object = Barracks\nEnd\n\
        CommandButton Command_Shed\n Command = DOZER_CONSTRUCT\n Object = Shed\nEnd\n\
        CommandButton Command_Mill\n Command = DOZER_CONSTRUCT\n Object = Mill\nEnd\n\
        CommandButton Command_Hut\n Command = DOZER_CONSTRUCT\n Object = Hut\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for worker in ["Worker", "Hand", "Smith", "Tower"] {
        let worker = rules.objects.named(worker).unwrap();
        names.unit_type(worker, &rules).unwrap();
    }
    let produced = Produced::of(&rules, names, Additions::default());
    // Each building's hole is a type, as its death spawns it. The barracks' rebuilds by the
    // hole's worker, which builds it; the shed's by the hand, the one that constructs and builds
    // it, as the worker does not and the tower constructs nothing; the mill's by none, as two build it and the worker neither; the hut's by
    // none, as its hole names no worker.
    for hole in ["barracks_hole", "shed_hole", "mill_hole", "hut_hole"] {
        assert!(produced.types.contains(&TypeName::named(hole)), "{hole}");
    }
    let rebuild = |hole| produced.added(&TypeName::named(hole)).rebuild;
    let by = |unit_type, builder| RebuildData {
        unit_type: declared(unit_type),
        builder: declared(builder),
        delay_ms: 20_000,
    };
    assert_eq!(rebuild("barracks_hole"), Some(by("barracks", "worker")));
    assert_eq!(rebuild("shed_hole"), Some(by("shed", "hand")));
    assert_eq!(rebuild("mill_hole"), None);
    assert_eq!(rebuild("hut_hole"), None);
    let dropped = produced.stores.losses.dropped(|loss| match loss {
        ImportLoss::Hole(dropped) => Some(dropped),
        _ => None,
    });
    // The drops come in the order production visits the buildings: the hand's mill before the
    // smith's hut.
    assert_eq!(
        dropped,
        [
            ("Mill", HoleDropCause::NoBuilder),
            ("Hut", HoleDropCause::NoWorker)
        ]
    );
}
