use campfire_codec::Toml;
use campfire_combat::UnitOffset;
use campfire_navigation::{LocomotorAppearance, RailStrikeData, ZeroHourLocomotor};
use campfire_values::{AnyOf, FilterData};
use campfire_vision::StealthData;

use super::*;
use crate::zero_hour::samples::declared;
use crate::zero_hour::types::model_bones::ModelBones;

/// The type of the unit `unit`.
fn unit(unit: ImportedUnit) -> ImportedType {
    ImportedType::Unit(Box::new(unit))
}
use crate::zero_hour::format::ini::ai_data_ini::samples::AI_DATA;
use crate::zero_hour::format::ini::locomotor_ini::samples::LOCOMOTORS;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::looks::object_flight::samples::shell_projectile;

/// The objects of each kind the import's rule of bodies tells apart.
const BODIES: &str = "Object Tank
  KindOf = VEHICLE
  Locomotor = SET_NORMAL TankTreads
  Locomotor = SET_NORMAL_UPGRADED JetWings
  Geometry = BOX
  GeometryMajorRadius = 15.0
  GeometryMinorRadius = 10.0
End
Object Jet
  Locomotor = SET_NORMAL None JetWings
  Geometry = SPHERE
  GeometryMajorRadius = 12.0
End
Object Raptor
  KindOf = VEHICLE AIRCRAFT
  Locomotor = SET_NORMAL RaptorWings
  Locomotor = SET_TAXIING JetTaxi
  Behavior = JetAIUpdate ModuleTag_09
    TakeoffPause = 500
    ReturnToBaseIdleTime = 10000
    OutOfAmmoDamagePerSecond = 10%
    SneakyOffsetWhenAttacking = -20.0
    AttackersMissPersistTime = 2000
  End
  Geometry = CYLINDER
  GeometryMajorRadius = 6.5
  GeometryHeight = 20.0
End
Object Bomber
  KindOf = VEHICLE AIRCRAFT
  Locomotor = SET_NORMAL RaptorWings
  Behavior = DeliverPayloadAIUpdate ModuleTag_09
    DoorDelay = 500
  End
  Geometry = CYLINDER
  GeometryMajorRadius = 6.5
  GeometryHeight = 20.0
End
Object Untaxied
  KindOf = VEHICLE AIRCRAFT
  Locomotor = SET_NORMAL RaptorWings
  Behavior = JetAIUpdate ModuleTag_09
  End
End
Object Heli
  KindOf = VEHICLE AIRCRAFT
  Locomotor = SET_NORMAL HeliRotors
  Geometry = CYLINDER
  GeometryMajorRadius = 6.5
  GeometryHeight = 20.0
End
Object Chute
  Locomotor = SET_NORMAL ChuteCanopy
  Geometry = CYLINDER
  GeometryMajorRadius = 6.5
  GeometryHeight = 20.0
End
Object Plummet
  Locomotor = SET_NORMAL FreeFall
End
Object Boat
  Locomotor = SET_NORMAL BoatHull
  Geometry = CYLINDER
  GeometryMajorRadius = 6.5
  GeometryHeight = 20.0
End
Object Amphibian
  Locomotor = SET_NORMAL AmphibiousTreads
  Geometry = CYLINDER
  GeometryMajorRadius = 6.5
  GeometryHeight = 20.0
End
Object Hover
  Locomotor = SET_NORMAL JetWings TankTreads
  Geometry = CYLINDER
  GeometryMajorRadius = 6.5
  GeometryHeight = 20.0
End
Object Barracks
  KindOf = STRUCTURE
  Geometry = BOX
  GeometryMajorRadius = 60.0
  GeometryMinorRadius = 70.0
  GeometryHeight = 49.0
End
Object Tower
  KindOf = STRUCTURE
  Geometry = CYLINDER
  GeometryMajorRadius = 8.5
End
Object Span
  KindOf = STRUCTURE BRIDGE
  IsBridge = Yes
  Geometry = BOX
  GeometryMajorRadius = 200.0
  GeometryMinorRadius = 18.0
  GeometryHeight = 2.0
End
Object RoundSpan
  KindOf = STRUCTURE BRIDGE
  IsBridge = Yes
  Geometry = CYLINDER
  GeometryMajorRadius = 8.5
End
Object Mine
  KindOf = STRUCTURE
  Geometry = BOX
  GeometryMajorRadius = 3.0
  GeometryMinorRadius = 3.0
  GeometryIsSmall = Yes
End
ObjectReskin BigMine Mine
  GeometryIsSmall = No
End
Object Shrub
  KindOf = STRUCTURE
End
Object Rock
End
Object Railing
  KindOf = IMMOBILE CLEARED_BY_BUILD
  FenceWidth = 27.5
  Geometry = BOX
  GeometryMajorRadius = 14.0
  GeometryMinorRadius = 1.0
  GeometryHeight = 10.0
  GeometryIsSmall = Yes
End
Object Rampart
  KindOf = STRUCTURE DEFENSIVE_WALL
  FenceWidth = 40.0
  FenceXOffset = 15.0
  Geometry = BOX
  GeometryMajorRadius = 20.0
  GeometryMinorRadius = 3.0
  GeometryHeight = 12.0
End
Object Lost
  Locomotor = SET_NORMAL NoSuchTreads
End
Object Train
  Locomotor = SET_NORMAL TankTreads
  Geometry = BOX
  GeometryMajorRadius = 112.0
  GeometryMinorRadius = 10.0
End
Object Flat
  KindOf = STRUCTURE
  Geometry = BOX
  GeometryMajorRadius = 5.0
  GeometryMinorRadius = 0.0
End
Object Huge
  KindOf = STRUCTURE
  GeometryMajorRadius = 2048.5
End
Object Dome
  KindOf = STRUCTURE
  Geometry = SPHERE
  GeometryMajorRadius = 5.0
  GeometryHeight = 9.0
End
Object Sunk
  KindOf = STRUCTURE
  Geometry = CYLINDER
  GeometryMajorRadius = 5.0
  GeometryHeight = -1.0
End
ObjectReskin WideTank Tank
  GeometryMajorRadius = 20.0
End
Object Rig
  BuildVariations = Tank WideTank
End
Object Mob
  Locomotor = SET_NORMAL TankTreads
  Geometry = CYLINDER
  GeometryMajorRadius = 6.5
  Body = ActiveBody ModuleTag_03
    MaxHealth = 100
  End
  Behavior = AIUpdateInterface ModuleTag_01
    Turret
      TurretTurnRate = 60
      ControlledWeaponSlots = PRIMARY
    End
    AutoAcquireEnemiesWhenIdle = Yes
  End
  Behavior = SpawnBehavior ModuleTag_02
    SpawnNumber = 10
    SpawnTemplateName = Tank
    AggregateHealth = Yes
  End
End
Object Rabble
  Locomotor = SET_NORMAL TankTreads
  Geometry = CYLINDER
  GeometryMajorRadius = 6.5
  Behavior = AIUpdateInterface ModuleTag_01
    Turret
      TurretTurnRate = 60
      ControlledWeaponSlots = PRIMARY
    End
    AutoAcquireEnemiesWhenIdle = Yes
  End
  Behavior = SpawnBehavior ModuleTag_02
    SpawnNumber = 10
    SpawnTemplateName = Tank
    AggregateHealth = Yes
    SlavesHaveFreeWill = Yes
  End
End
";

#[test]
fn an_objects_type_drives_by_its_ground_locomotor_and_has_its_body_of_its_height() {
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[BODIES]))
    };
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    let of = |name: &str| ImportedType::of(rules.objects.named(name).unwrap(), &rules);
    let int = Num::int;
    let half = |x: i64| Num::from_bits(x << (Num::FRAC_BITS - 1));
    let body = |shape: Option<BodyShape>, height| {
        let shape = shape.unwrap().raised(height).unwrap();
        Some(CollisionData { shape, layer: None })
    };
    let circle = BodyShape::circle;
    let boxed = BodyShape::box_sized;
    let drives = |speed, turn_rate, radius: Num, height, gait| {
        unit(ImportedUnit {
            life: None,
            pools: None,
            tags: None,
            stats: StatsData::from([
                (Stat::Engine(EngineStat::MoveSpeed), StatValue::flat(speed)),
                (
                    Stat::Engine(EngineStat::TurnRate),
                    StatValue::flat(turn_rate),
                ),
            ]),
            collision: body(circle(radius), height),
            variations: None,
            combat: None,
            turret: None,
            bounty: None,
            income: None,
            navigation: UnitNavigationData::new(gait, radius * radius),
            deck: None,
            flattens: false,
            crush: None,
            topple: None,
            railcar: None,
            mover: None,
            second_life: None,
            undying: None,
            flight: None,
            sortie: None,
            acquire: None,
            retaliate: None,
            vision: None,
            wander: None,
            lifespan: None,
            trampled: false,
            remains: None,
        })
    };
    let stands = |body| {
        unit(ImportedUnit {
            life: None,
            pools: None,
            tags: None,
            stats: StatsData::default(),
            collision: body,
            variations: None,
            combat: None,
            turret: None,
            bounty: None,
            income: None,
            navigation: None,
            deck: None,
            flattens: false,
            crush: None,
            topple: None,
            railcar: None,
            mover: None,
            second_life: None,
            undying: None,
            flight: None,
            sortie: None,
            acquire: None,
            retaliate: None,
            vision: None,
            wander: None,
            lifespan: None,
            trampled: false,
            remains: None,
        })
    };
    // A structure stands of the tag of its kind, and one of a body, not small, flattens the
    // ground under its sites.
    let structure = |body: Option<CollisionData>| {
        unit(ImportedUnit {
            tags: Some(TypeTagsData(vec![declared("structure")])),
            flattens: body.is_some(),
            ..stands(body).into_unit()
        })
    };
    // The tank drives on its treads, 30.5 m and 90° a second; a box of half extents 15 and 10
    // bounds a circle of √(15² + 10²) = √325 = 18.02775637…, in `f32` the nearest of 19 bits past
    // the point, 9,451,736 · 2⁻¹⁹ = 18.0277557373…, exactly 302,455,552 · 2⁻²⁴ as a `Num`. Its
    // geometry names no height, so it has the game's default, 1 m. A `VEHICLE`, tagged `vehicle`,
    // it drives through a crowd, of a weight of its radius squared, as every type that drives
    // weighs (04-capabilities/navigation.md, A unit has a weight).
    let tank = of("Tank").unwrap();
    let radius = Num::from_bits(302_455_552);
    let vehicle = unit(ImportedUnit {
        tags: Some(TypeTagsData(vec![declared("vehicle")])),
        ..drives(half(61), int(90), radius, int(1), Gait::Drive).into_unit()
    });
    assert_eq!(tank, vehicle);
    assert_eq!(tank.move_speed(), Some(half(61)));
    // The jet only flies: no stats, and no body. The hover craft's first normal locomotor
    // flies, and its second drives, a cylinder's major radius 6.5, 20 m tall.
    assert_eq!(of("Jet").unwrap(), stands(None));
    assert_eq!(of("Jet").unwrap().move_speed(), None);
    assert_eq!(
        of("Hover").unwrap(),
        drives(half(61), int(90), half(13), int(20), Gait::Step)
    );
    // The boat moves by its hull on the surface water alone, and the amphibian by its treads on
    // the ground, the water and rubble, each a cylinder of 6.5 by 20 (09-zero-hour.md, Water is
    // a surface; 09-zero-hour.md, A dead building stands as rubble).
    let on = |speed, turn_rate, surfaces: &[&str]| {
        let mut unit = drives(speed, turn_rate, half(13), int(20), Gait::Step).into_unit();
        let surfaces = surfaces.iter().map(|&name| declared(name)).collect();
        unit.navigation = unit.navigation.and_then(|data| data.on(surfaces));
        self::unit(unit)
    };
    assert_eq!(of("Boat").unwrap(), on(int(20), int(60), &["water"]));
    assert_eq!(
        of("Amphibian").unwrap(),
        on(half(61), int(90), &["ground", "water", "rubble"])
    );
    // Under the game's default gravity of 900 a second squared, the helicopter's lift of 120
    // lifts it not, so its flight is none the engine holds; under the shipped 64, it hovers at
    // 150 m and 180° a second on the air layer, stepping as a soldier, at 100 m, an air target
    // past 30 m, climbing by its lift of 120 against the gravity of 64, and driving by its
    // locomotor.
    assert_eq!(of("Heli"), Err(TypeError::Flight));
    let mut shipped = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[BODIES]))
    };
    shipped.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    shipped.game_data.gravity = -64.0;
    let heli = ImportedType::of(shipped.objects.named("Heli").unwrap(), &shipped).unwrap();
    let lift = FlightLift::new(int(120), int(64)).unwrap();
    let flight = FlightData::new(int(100), FlightRise::Lift(lift), int(30)).unwrap();
    // Each drives by its hover, of no acceleration, braking and turning at the template's
    // `BIGNUM`, so at the world's bound, three points past five radii of 6.5, and never pushed
    // out of a cell, as a flier.
    let hover = ImportedMover {
        locomotor: ZeroHourLocomotor {
            min_turn_speed: Vec3::BOUND,
            three_point: half(65),
            corrects: false,
            ..ZeroHourLocomotor::of(LocomotorAppearance::Hover, Vec3::BOUND)
        },
        acceleration: Num::ZERO,
        hurt: None,
        attack: None,
        home: None,
    };
    let hovering = |unit: &mut ImportedUnit, speed: Num| {
        unit.stats = StatsData::from([
            (Stat::Engine(EngineStat::MoveSpeed), StatValue::flat(speed)),
            (
                Stat::Engine(EngineStat::TurnRate),
                StatValue::flat(int(180)),
            ),
            (
                Stat::Engine(EngineStat::Acceleration),
                StatValue::flat(Num::ZERO),
            ),
        ]);
        unit.mover = Some(hover);
    };
    let mut hovers = drives(int(150), int(180), half(13), int(20), Gait::Step).into_unit();
    hovering(&mut hovers, int(150));
    let shape = hovers.collision.unwrap().shape;
    hovers.collision = Some(CollisionData {
        shape,
        layer: Some(declared("air")),
    });
    hovers.flight = Some(flight);
    hovers.tags = Some(TypeTagsData(vec![
        declared("vehicle"),
        declared("aircraft"),
    ]));
    assert_eq!(heli, unit(hovers));
    // The chute's canopy, of a height below the ground, hovers at 0, sinking and climbing at its
    // limit of 15 m a second, under any gravity, its lift aside, and an air target at every
    // height; the free fall, of no limit, flies none the engine holds.
    let chute = of("Chute").unwrap();
    let sinks = FlightData::new(Num::ZERO, FlightRise::Climb(int(15)), Vec3::BOUND).unwrap();
    let mut canopy = drives(int(60), int(180), half(13), int(20), Gait::Step).into_unit();
    hovering(&mut canopy, int(60));
    canopy.collision = Some(CollisionData {
        shape,
        layer: Some(declared("air")),
    });
    canopy.flight = Some(sinks);
    assert_eq!(chute, unit(canopy));
    assert!(chute.flies() && !chute.flies_on_wings());
    assert!(!of("Tank").unwrap().flies());
    assert_eq!(of("Plummet"), Err(TypeError::Flight));
    // The Raptor's wings, of the helicopter's lift and height, fly at 175 m and 120° a second by
    // their locomotor, at least 60 m a second round a circle of 100 m; its sortie waits its 500
    // ms, taxis at its taxi locomotor's 50 m a second, goes home after its 10,000 ms idle, and
    // stranded loses 10% of its life a second, the game's `f32` of 0.1, as unresistable damage;
    // shots at it aim 20 m behind it as it attacks and 2,000 ms after, 60 frames.
    let raptor = ImportedType::of(shipped.objects.named("Raptor").unwrap(), &shipped).unwrap();
    let wings = WingsData::new(int(60), int(100)).unwrap();
    let mut flies = drives(int(175), int(120), half(13), int(20), Gait::Step).into_unit();
    flies.collision = Some(CollisionData {
        shape,
        layer: Some(declared("air")),
    });
    // Its wings at least 60 m a second, braking at the template's `BIGNUM`, the world's bound.
    flies.stats = StatsData::from([
        (
            Stat::Engine(EngineStat::MoveSpeed),
            StatValue::flat(int(175)),
        ),
        (
            Stat::Engine(EngineStat::TurnRate),
            StatValue::flat(int(120)),
        ),
        (
            Stat::Engine(EngineStat::Acceleration),
            StatValue::flat(int(120)),
        ),
    ]);
    flies.mover = Some(ImportedMover {
        locomotor: ZeroHourLocomotor {
            min_speed: int(60),
            min_turn_speed: Vec3::BOUND,
            three_point: half(65),
            corrects: false,
            ..ZeroHourLocomotor::of(LocomotorAppearance::Wings, Vec3::BOUND)
        },
        acceleration: int(120),
        hurt: None,
        attack: None,
        home: None,
    });
    flies.flight = Some(flight.winged(wings));
    flies.tags = Some(TypeTagsData(vec![
        declared("vehicle"),
        declared("aircraft"),
    ]));
    flies.sortie = Some(SortieData {
        pause_ms: 500,
        acceleration: int(120),
        taxi_speed: int(50),
        idle_ms: Some(10_000),
        stranded: Some(StrandedData {
            share: game_float::to_num(0.1).unwrap(),
            kind: declared("unresistable"),
        }),
        attack_drive_ms: None,
        home_drive: false,
        aim_offset: Some(AimOffsetData {
            along: int(-20),
            persist_ms: 2000,
        }),
    });
    assert_eq!(raptor, unit(flies.clone()));
    // A delivery's transport flies the same wings with no sortie, as no airfield parks it.
    let bomber = ImportedType::of(shipped.objects.named("Bomber").unwrap(), &shipped).unwrap();
    flies.sortie = None;
    assert_eq!(bomber, unit(flies));
    // Wings of no circling radius circle at their least turn, their least speed over their turn
    // rate: 60 m a second at 25° a second, 60 ÷ (25π ÷ 180) ≈ 137.51 m, to the `f32`'s rounding
    // of its frame and of π; wings that circle the other way, or turn not at all, the engine's
    // wings do not hold.
    shipped
        .locomotors
        .read(
            b"Locomotor Least\n MinSpeed = 60\n TurnRate = 25\n Appearance = WINGS\nEnd\n\
              Locomotor Back\n CirclingRadius = -100\n Appearance = WINGS\nEnd\n\
              Locomotor Stiff\n MinSpeed = 60\n Appearance = WINGS\nEnd\n",
        )
        .unwrap();
    let circling = |name: &str| ImportedType::circling(shipped.locomotors.get(name).unwrap());
    let least = circling("Least").unwrap();
    assert!((least - 137.509_87).abs() < 1e-3, "{least}");
    assert_eq!(circling("RaptorWings"), Ok(100.0));
    assert_eq!(circling("Back"), Err(TypeError::Flight));
    assert_eq!(circling("Stiff"), Err(TypeError::Flight));
    // A jet of no taxi locomotor has no speed on the ground, so its sortie is none.
    let untaxied = shipped.objects.named("Untaxied").unwrap();
    assert_eq!(ImportedType::of(untaxied, &shipped), Err(TypeError::Sortie));
    // A train's box bounds a circle of √(112² + 10²) ≈ 112.4 m, which it collides by, as the
    // original's `PhysicsBehavior::onCollide` takes it; its room is the mode's.
    #[expect(
        clippy::imprecise_flops,
        reason = "the bounding circle's own arithmetic"
    )]
    let train = game_float::to_num((112.0_f32 * 112.0 + 10.0 * 10.0).sqrt()).unwrap();
    assert_eq!(
        of("Train").unwrap(),
        drives(half(61), int(90), train, int(1), Gait::Step)
    );
    // A structure that is not small: a box of twice its radii, 120 × 140, 49 m tall; a
    // cylinder's circle of its radius 8.5; one of no geometry the game's sphere of radius 1,
    // whose height is its radius whatever its `GeometryHeight`, as `GeometryInfo::set` takes
    // it, and the sphere 5 m wide with a height of 9 m, 5 m tall.
    assert_eq!(
        of("Barracks").unwrap(),
        structure(body(boxed([int(120), int(140)]), int(49)))
    );
    assert_eq!(
        of("Tower").unwrap(),
        structure(body(circle(half(17)), int(1)))
    );
    assert_eq!(
        of("Shrub").unwrap(),
        structure(body(circle(int(1)), int(1)))
    );
    assert_eq!(of("Dome").unwrap(), structure(body(circle(int(5)), int(5))));
    // A landmark bridge's box, 400 × 36 and 2 m tall, is its deck; a bridge of a circle holds
    // none the engine holds.
    let span = structure(body(boxed([int(400), int(36)]), int(2))).into_unit();
    assert_eq!(
        of("Span").unwrap(),
        unit(ImportedUnit {
            deck: Some(DeckUnitData),
            ..span
        })
    );
    assert_eq!(of("RoundSpan"), Err(TypeError::Deck));
    // A small structure and an object of no kind block nothing; a reskin's own geometry
    // makes its mine large, a box of 6 × 6.
    assert_eq!(of("Mine").unwrap(), structure(None));
    assert_eq!(of("Rock").unwrap(), stands(None));
    // A fence is a box of its line, 27.5 × 2 and 10 m tall, though no structure, and small, and its
    // geometry 28 wide, a crusher walks through it, and a build clears it; a defensive wall's fence
    // is no line, and its box its geometry's, 40 × 6.
    assert_eq!(
        of("Railing").unwrap(),
        unit(ImportedUnit {
            tags: Some(TypeTagsData(vec![
                declared("cleared_by_build"),
                declared("wall")
            ])),
            trampled: true,
            remains: None,
            ..stands(body(boxed([half(55), int(2)]), int(10))).into_unit()
        })
    );
    assert_eq!(
        of("Rampart").unwrap(),
        unit(ImportedUnit {
            tags: Some(TypeTagsData(vec![declared("structure"), declared("wall")])),
            flattens: true,
            ..stands(body(boxed([int(40), int(6)]), int(12))).into_unit()
        })
    );
    // A build places the box and the cylinder, and no small structure.
    let built = ["Barracks", "Tower", "Mine"].map(|name| of(name).unwrap().has_body());
    assert_eq!(built, [true, true, false]);
    assert_eq!(
        of("BigMine").unwrap(),
        structure(body(boxed([int(6), int(6)]), int(1)))
    );
    // A locomotor no file defines refuses the type, as the game refuses it.
    assert_eq!(
        of("Lost"),
        Err(TypeError::NoLocomotor("NoSuchTreads".to_owned()))
    );
    // A box of no width, a circle past the widest body's 2,048 m, and a height below 0, a
    // unit type's load refuses, so the import refuses them first.
    assert_eq!(of("Flat"), Err(TypeError::Body));
    assert_eq!(of("Huge"), Err(TypeError::Body));
    assert_eq!(of("Sunk"), Err(TypeError::Body));
    // The rig, of the tank and its reskin of a box 20 wide, of a circle of √(20² + 10²): the
    // tank's type, of the body of each in place of its own collision, writes them as its
    // `variations`, has a body, and reaches as far as the wider
    // (04-capabilities/00-overview.md, A unit type may vary its units).
    let wide = of("WideTank").unwrap().into_unit().collision;
    let tank = tank.into_unit();
    assert_ne!(wide, tank.collision);
    let bodies = [tank.collision.clone(), wide.clone()].map(|collision| VariationData {
        collision: collision.unwrap(),
    });
    // The mob leads its spawns: it has no life, walk, body, turret or scan of its own, its active
    // body's 100 life among them, so it stands of none. The rabble's spawns act on their own, so it
    // drives as the hover craft, of its turret and its scan (09-zero-hour.md, The import converts a
    // mob).
    let mob = of("Mob").unwrap();
    let led = ImportedType::Leader(ImportedLeader { tags: None });
    assert_eq!(mob, led);
    assert!(mob.leads() && !mob.walks() && !mob.has_body());
    let rabble = of("Rabble").unwrap();
    assert!(!rabble.leads() && rabble.walks());
    let rabble = rabble.into_unit();
    assert!(rabble.turret.is_some() && rabble.acquire.is_some());
    assert_eq!(rabble.collision, body(circle(half(13)), int(1)));
    let rig = of("Rig").unwrap();
    let varied = unit(ImportedUnit {
        collision: None,
        variations: Some(VariationsData(bodies.into())),
        ..tank
    });
    assert_eq!(rig, varied);
    assert!(rig.has_body());
    let wide_reach = wide.unwrap().shape.circle_radius().unwrap();
    assert_eq!(rig.reach(Num::ZERO), Some([wide_reach; 2]));
    let mut writer = SectionWriter::default();
    rig.write(&mut writer, &TypeAdditions::default());
    let written = Toml::write(&writer.into_table());
    assert!(
        written.contains("[[variations]]") && !written.contains("[collision]"),
        "{written}"
    );
}

/// The objects of each kind of life and of turret the import tells apart.
const LIVING: &str = "Object Soldier
  KindOf = INFANTRY
  Body = ActiveBody ModuleTag_01
    MaxHealth = 180.0
    InitialHealth = 180.0
  End
  ArmorSet
    Conditions = PLAYER_UPGRADE
    Armor = ChemSuitArmor
  End
  ArmorSet
    Conditions = None
    Armor = HumanArmor
  End
End
Object Center
  KindOf = STRUCTURE MP_COUNT_FOR_VICTORY FS_BASE_DEFENSE TECH_BASE_DEFENSE COMMANDCENTER
  BuildCost = 2000
  Body = StructureBody ModuleTag_02
    MaxHealth = 5000.0
  End
End
Object Worker
  KindOf = INFANTRY DOZER HARVESTER
  Body = ActiveBody ModuleTag_01
    MaxHealth = 100
  End
End
Object Technical
  KindOf = VEHICLE SALVAGER WEAPON_SALVAGER
  IsTrainable = Yes
  Body = ActiveBody ModuleTag_01
    MaxHealth = 100
  End
End
Object Colonel
  KindOf = INFANTRY HERO
  Body = ActiveBody ModuleTag_01
    MaxHealth = 100
  End
End
Object Pilot
  KindOf = INFANTRY IGNORES_SELECT_ALL
  Body = ActiveBody ModuleTag_01
    MaxHealth = 100
  End
End
Object Stinger
  KindOf = INFANTRY SPAWNS_ARE_THE_WEAPONS
  Body = ActiveBody ModuleTag_01
    MaxHealth = 100
  End
End
Object Hardened
  KindOf = VEHICLE AIRCRAFT EMP_HARDENED
  Body = ActiveBody ModuleTag_01
    MaxHealth = 100
  End
End
Object Field
  KindOf = CLEANUP_HAZARD
  Body = ActiveBody ModuleTag_01
    MaxHealth = 100
  End
End
Object Pyramid
  KindOf = UNATTACKABLE
  Body = ActiveBody ModuleTag_01
    MaxHealth = 100
  End
End
Object Bunker
  KindOf = VEHICLE FS_FACTORY
  Body = ActiveBody ModuleTag_01
    MaxHealth = 100
  End
End
Object Cannon
  KindOf = VEHICLE
  Body = ActiveBody ModuleTag_01
    MaxHealth = 100
  End
  Behavior = DeployStyleAIUpdate ModuleTag_02
    Turret
      TurretTurnRate = 80
    End
    PackTime = 1000
    UnpackTime = 3333
  End
End
Object Unsteady
  Body = ActiveBody ModuleTag_01
    MaxHealth = 100
  End
  Behavior = DeployStyleAIUpdate ModuleTag_02
    UnpackTime = -5
  End
End
Object Wall
  KindOf = MP_COUNT_FOR_VICTORY
  FenceWidth = 20
  Body = ActiveBody ModuleTag_03
    MaxHealth = 10
  End
  ArmorSet
    Conditions = None
    Armor = None
  End
End
Object Gunner
  Behavior = AIUpdateInterface ModuleTag_07
    Turret
      TurretTurnRate = 60
      ControlledWeaponSlots = SECONDARY
      TurretFireAngleSweep = SECONDARY 60
      TurretSweepSpeedModifier = SECONDARY 2.0
      TurretFireAngleSweep = PRIMARY 10
    End
    AutoAcquireEnemiesWhenIdle = Yes ATTACK_BUILDINGS
    MoodAttackCheckRate = 250
  End
End
Object Launcher
  Behavior = AIUpdateInterface ModuleTag_07
    Turret
      TurretTurnRate = 60
      TurretPitchRate = 30
      AllowsPitch = Yes
      FirePitch = 70
      NaturalTurretPitch = 10
      ControlledWeaponSlots = PRIMARY
    End
  End
End
Object Aimer
  Behavior = AIUpdateInterface ModuleTag_07
    Turret
      TurretTurnRate = 60
      AllowsPitch = Yes
      MinPhysicalPitch = -20
      ControlledWeaponSlots = PRIMARY
    End
  End
End
Object Stiff
  Behavior = AIUpdateInterface ModuleTag_07
    Turret
      TurretTurnRate = 60
      TurretPitchRate = 0
      AllowsPitch = Yes
      ControlledWeaponSlots = PRIMARY
    End
  End
End
Object Idle
  Behavior = AIUpdateInterface ModuleTag_07
    Turret
      TurretTurnRate = 60
    End
    AutoAcquireEnemiesWhenIdle = Yes Stealthed
  End
End
Object Digger
  Behavior = DozerAIUpdate ModuleTag_07
    AutoAcquireEnemiesWhenIdle = Yes
  End
End
Object Cleaner
  Behavior = AIUpdateInterface ModuleTag_07
    AutoAcquireEnemiesWhenIdle = No
  End
  Behavior = CleanupHazardUpdate ModuleTag_08
    WeaponSlot = SECONDARY
    ScanRate = 1000
    ScanRange = 100
  End
End
Object Fixed
  Behavior = AIUpdateInterface ModuleTag_07
    Turret
      TurretTurnRate = 0
      ControlledWeaponSlots = PRIMARY
    End
    AutoAcquireEnemiesWhenIdle = No NotWhileAttacking
    MoodAttackCheckRate = 250
  End
End
Object Ghost
  BuildCost = 100
  Body = ImmortalBody ModuleTag_04
    MaxHealth = 100
  End
End
Object Marker
  KindOf = UNATTACKABLE
  Body = ImmortalBody ModuleTag_04
    MaxHealth = 100
  End
End
Object Hollow
  Body = ActiveBody ModuleTag_05
  End
End
ObjectReskin Veteran Soldier
  Body = ActiveBody ModuleTag_06
    MaxHealth = 9999
  End
End
Object Derrick
  Body = StructureBody ModuleTag_01
    MaxHealth = 1000
  End
  Behavior = AutoDepositUpdate ModuleTag_02
    DepositTiming = 1000
    DepositAmount = 200
    InitialCaptureBonus = 1000
  End
End
Object Display
  Body = StructureBody ModuleTag_01
    MaxHealth = 1000
  End
  Behavior = AutoDepositUpdate ModuleTag_02
    DepositTiming = 1000
    DepositAmount = 200
    ActualMoney = No
  End
End
Object Patriot
  KindOf = PROJECTILE SMALL_MISSILE
  Body = ActiveBody ModuleTag_01
    MaxHealth = 100
  End
  ArmorSet
    Conditions = None
    Armor = ProjectileArmor
  End
  Behavior = SlowDeathBehavior ModuleTag_02
    DestructionDelay = 100
  End
  Behavior = AutoDepositUpdate ModuleTag_03
    DepositTiming = 1000
    DepositAmount = 200
  End
End
Object Shell
  KindOf = PROJECTILE BALLISTIC_MISSILE
End
";

#[test]
fn a_living_object_lives_by_its_body_and_takes_its_starting_armor_its_tags_and_its_turret() {
    let ini = ObjectIni::of(&[LIVING]);
    let of =
        |name: &str| ImportedType::of(ini.named(name).unwrap(), &ZeroHourRules::default()).unwrap();
    let lives = |life: i64, armor: Option<&str>, tags: Vec<&str>| {
        unit(ImportedUnit {
            life: Some(Num::int(life)),
            pools: Some(TypePoolsData(vec![declared("life")])),
            tags: (!tags.is_empty())
                .then(|| TypeTagsData(tags.into_iter().map(declared).collect())),
            stats: StatsData::from([(
                Stat::named("life").unwrap(),
                StatValue::flat(Num::int(life)),
            )]),
            collision: None,
            variations: None,
            combat: Some(CombatPatch {
                armor: armor.map(|armor| DeclaredName::new(armor).unwrap()),
                ..CombatPatch::default()
            }),
            turret: None,
            bounty: None,
            income: None,
            navigation: None,
            deck: None,
            flattens: false,
            trampled: false,
            remains: None,
            crush: None,
            topple: None,
            railcar: None,
            mover: None,
            second_life: None,
            undying: None,
            flight: None,
            sortie: None,
            acquire: None,
            retaliate: None,
            vision: None,
            wander: None,
            lifespan: None,
        })
    };
    // The soldier lives by its active body, 180, in the armor of its set of no condition,
    // the second it gives, by the name the mode declares, and in its set of `PLAYER_UPGRADE`'s
    // while it holds that flag's tag; a reskin keeps its base's body, as its table reads none.
    let mut soldier = lives(180, Some("humanarmor"), vec!["infantry"]).into_unit();
    soldier.combat = Some(CombatPatch {
        armor: Some(declared("humanarmor")),
        armors: Some(vec![TaggedArmorData {
            when: TagFilterData::new(FilterData::parse("all:armor_upgrade").unwrap().tags),
            armor: declared("chemsuitarmor"),
        }]),
        ..CombatPatch::default()
    });
    assert_eq!(of("Soldier"), unit(soldier));
    assert_eq!(of("Veteran"), of("Soldier"));
    // A `DeployStyleAIUpdate` deploys its unit over its `UnpackTime` of 3,333 ms,
    // ⌈3333 · 0.03⌉ = 100 frames, 3,333 ms, and packs it over its 1,000 ms, 30 frames, holding the
    // rules package's `deployed`; a time below 0 is no time the game holds.
    let deploy = DeployData {
        unpack_ms: 3333,
        pack_ms: 1000,
        modifier: declared("deployed"),
    };
    let cannon = of("Cannon").into_unit().combat.unwrap();
    assert_eq!(cannon.deploy, Some(deploy));
    let unsteady = ImportedType::of(ini.named("Unsteady").unwrap(), &ZeroHourRules::default());
    assert_eq!(unsteady, Err(TypeError::Deploy));
    // A worker, a hero and a pilot select all passes over take the tags the selection's keys
    // take by, beside their infantry's; a trainable salvager the tags a salvage crate tests;
    // infantry whose spawns are its weapons and an aircraft hardened against an EMP the tags an
    // EMP tests, a hazard the tag a cleanup scans for, an unattackable object the tag no attack
    // targets, and a faction's kind of no structure no faction structure's.
    for (name, tags) in [
        ("Worker", vec!["infantry", "dozer", "harvester"]),
        (
            "Technical",
            vec!["vehicle", "salvager", "weapon_salvager", "trainable"],
        ),
        ("Colonel", vec!["infantry", "hero"]),
        ("Pilot", vec!["infantry", "ignores_select_all"]),
        ("Stinger", vec!["infantry", "spawns_are_the_weapons"]),
        ("Hardened", vec!["vehicle", "aircraft", "emp_hardened"]),
        ("Field", vec!["cleanup_hazard"]),
        ("Pyramid", vec!["unattackable"]),
        ("Bunker", vec!["vehicle"]),
    ] {
        assert_eq!(of(name), lives(100, None, tags), "{name}");
    }
    // A command center that counts for victory and defends a base lives by its structure body, of
    // no armor, and of no geometry stands as the game's sphere of radius 1, 1 m tall, of the tags
    // of the four and of a faction structure, a structure of a faction's kind; an object of the kind that is no structure, of an armor of `None`, counts
    // for none, and of a fence's width is a wall.
    let shape = BodyShape::circle(Num::ONE)
        .unwrap()
        .raised(Num::ONE)
        .unwrap();
    // Its build cost of 2,000 is its bounty's cost, in money.
    let center = unit(ImportedUnit {
        collision: Some(CollisionData { shape, layer: None }),
        variations: None,
        flattens: true,
        bounty: Some(BountyData {
            resource: declared("money"),
            pays: Pays::Cost(2000),
        }),
        ..lives(
            5000,
            None,
            vec![
                "counts_for_victory",
                "structure",
                "base_defense",
                "tech_base_defense",
                "command_center",
                "faction_structure",
            ],
        )
        .into_unit()
    });
    assert_eq!(of("Center"), center);
    // A wall, a fence 20 m long, is a box of its line, 1 m tall as its geometry is none, which a
    // crusher walks through.
    let wall = lives(10, None, vec!["wall"]).into_unit();
    let line = BodyShape::box_sized([Num::int(20), Num::int(2)]).unwrap();
    let wall = unit(ImportedUnit {
        collision: Some(CollisionData {
            shape: line.raised(Num::int(1)).unwrap(),
            layer: None,
        }),
        trampled: true,
        ..wall
    });
    assert_eq!(of("Wall"), wall);
    // The derrick's deposit pays 200 money each 1,000 ms, 30 frames, and 1,000 at a capture; a
    // deposit of no actual money pays nothing.
    assert_eq!(
        of("Derrick").into_unit().income,
        Some(IncomeData {
            resource: declared("money"),
            pays: IncomePays::Amount(200),
            period_ms: 1000,
            capture: 1000,
        })
    );
    assert_eq!(of("Display").into_unit().income, None);
    // A body of no most life gives no life, no combat, and no bounty, whatever its cost; an
    // immortal body gives its life, 100, but to an unattackable marker, which has none.
    let hollow = of("Hollow").into_unit();
    assert_eq!(
        (hollow.pools, hollow.combat, hollow.bounty),
        (None, None, None)
    );
    assert_eq!(of("Ghost").into_unit().life, Some(Num::int(100)));
    let marker = of("Marker").into_unit();
    assert_eq!((marker.life, marker.undying), (None, None));
    // A type's death actions join its `combat`, beside its armor, or alone of a type of none.
    let deaths = TypeAdditions {
        deaths: vec![declared("crate_a"), declared("crate_b")],
        ..TypeAdditions::default()
    };
    let combat = |name: &str| {
        let mut writer = SectionWriter::default();
        of(name).write(&mut writer, &deaths);
        let written = Toml::write(&writer.into_table());
        let combat = written.split("[combat]\n").nth(1).unwrap_or_default();
        combat.split("\n\n").next().unwrap().trim_end().to_owned()
    };
    let named = "deaths = [\"crate_a\", \"crate_b\"]";
    assert_eq!(
        combat("Soldier"),
        format!("armor = \"humanarmor\"\n{named}")
    );
    assert_eq!(combat("Ghost"), named);
    // The gunner's turret turns 60° a second, and carries its `SECONDARY` slot; a turret of no
    // weapon, or of no turn, is none.
    let turret = TurretPatch {
        turn_rate: Some(Num::int(60)),
        ..TurretPatch::default()
    };
    let turret_of = |name: &str| of(name).into_unit().turret.map(|turret| turret.patch);
    assert_eq!(turret_of("Gunner"), Some(turret.clone()));
    assert_eq!(
        of("Gunner").into_unit().turret.map(|turret| turret.slots),
        Some([false, true, false])
    );
    assert_eq!((turret_of("Idle"), turret_of("Fixed")), (None, None));
    // The launcher's pitches 30° a second to its fire pitch of 70°, back to its rest of 10°, no
    // lower than level; the aimer's, of no fire pitch, at 0.01 radians a frame, 17.19° a second,
    // toward its target no lower than −20°; a pitch of no rate is none.
    let pitch = |turret: Option<TurretPatch>| turret?.pitch;
    let launcher = TurretPitchData::new(Num::int(30), Some(Num::int(70)), Num::ZERO, Num::int(10));
    assert_eq!(pitch(turret_of("Launcher")), launcher);
    let rate = num(0.01 * 30.0 / (std::f32::consts::PI / 180.0)).unwrap();
    let aimer = TurretPitchData::new(rate, None, Num::int(-20), Num::ZERO);
    assert_eq!(pitch(turret_of("Aimer")), aimer);
    assert_eq!(turret_of("Stiff"), Some(turret));
    // Written with its model's bones, the launcher's turret turns about its turret bone's pivot,
    // and pitches about its pitch bone's.
    let point = |[x, y, z]: [i64; 3]| UnitOffset::new([x, y, z].map(Num::int)).unwrap();
    let bones = ModelBones {
        pivot: Some(point([1, 2, 3])),
        pitch_pivot: Some(point([0, 4, 0])),
        ..ModelBones::default()
    };
    let mut writer = SectionWriter::default();
    let added = TypeAdditions {
        bones: Some(bones),
        ..TypeAdditions::default()
    };
    of("Launcher").write(&mut writer, &added);
    let written = Toml::write(&writer.into_table());
    let turret = "[turret]\npivot = [\"1\", \"2\", \"3\"]\nturn_rate = \"60\"\n\n\
                  [turret.pitch]\nfire_deg = \"70\"\nleast_deg = \"0\"\npivot = [\"0\", \"4\", \"0\"]\n\
                  rest_deg = \"10\"\nturn_rate = \"30\"\n";
    assert!(written.contains(turret), "{written}");
    // Of weapons `a` and `c` in `PRIMARY` and `b` in `SECONDARY`, the gunner's turret carries
    // `b` alone, at place 1, as it controls `SECONDARY`; of `b` alone in both, every weapon, so no
    // place is written; of none, its places are none of them.
    let names =
        |names: &[&str]| -> Vec<DeclaredName> { names.iter().map(|name| declared(name)).collect() };
    let places = |all: &[&str], by_slot: &[&[&str]]| {
        let (all, by_slot) = (
            names(all),
            by_slot.iter().map(|slot| names(slot)).collect::<Vec<_>>(),
        );
        let mut writer = SectionWriter::default();
        let added = TypeAdditions {
            weapons: all,
            weapon_slots: by_slot,
            ..TypeAdditions::default()
        };
        of("Gunner").write(&mut writer, &added);
        Toml::write(&writer.into_table())
            .lines()
            .find(|line| line.starts_with("places"))
            .map(str::to_owned)
    };
    assert_eq!(
        places(&["a", "b", "c"], &[&["a", "c"], &["b"]]),
        Some("places = [1]".to_owned())
    );
    assert_eq!(places(&["b"], &[&["b"], &["b"]]), None);
    assert_eq!(places(&["a"], &[&["a"]]), Some("places = []".to_owned()));
    // It sweeps `SECONDARY` 60° either side at twice its turn, so `b` at place 1; `PRIMARY`'s
    // sweep of 10° sweeps nothing, as it carries no `PRIMARY` weapon; of none in `SECONDARY`, it
    // sweeps none.
    let sweeps = |all: &[&str], by_slot: &[&[&str]]| {
        let added = TypeAdditions {
            weapons: names(all),
            weapon_slots: by_slot.iter().map(|slot| names(slot)).collect(),
            ..TypeAdditions::default()
        };
        let mut writer = SectionWriter::default();
        of("Gunner").write(&mut writer, &added);
        let written = Toml::write(&writer.into_table());
        let sweeps = written.split("[[turret.sweeps]]\n").skip(1);
        sweeps
            .map(|sweep| sweep.split("\n\n").next().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        sweeps(&["a", "b", "c"], &[&["a", "c"], &["b"]]),
        ["deg = \"60\"\nplace = 1\nspeed = \"2\"\n"]
    );
    assert!(sweeps(&["a"], &[&["a"]]).is_empty());
    let sweep = |deg: f32, speed: f32| IniTurretSweep { deg, speed };
    assert_eq!(
        ImportedType::sweep(sweep(60.0, 2.0)),
        Ok(Some(SlotSweep {
            deg: Num::int(60),
            speed: Num::int(2),
        }))
    );
    assert_eq!(ImportedType::sweep(sweep(0.0, 2.0)), Ok(None));
    assert_eq!(
        ImportedType::sweep(sweep(181.0, 1.0)),
        Err(TypeError::Turret)
    );
    assert_eq!(
        ImportedType::sweep(sweep(10.0, 0.0)),
        Err(TypeError::Turret)
    );
    // The gunner scans each 250 ms, ⌈250 × 0.03⌉ = 8 frames, written as ⌊8 × 100 / 3⌋ = 266 ms,
    // for every hostile unit, as it attacks buildings; the idle turret each 2,000 ms, 60 frames,
    // by default, and for the targets of the rules data's defaults; a `No` scans for none. The
    // gunner scans only while it does not hide, the turret of `Stealthed` whatever it is
    // (04-capabilities/control.md, A hiding unit scans as its type allows).
    let hostiles = FilterData::parse("hostiles").unwrap();
    let shown = RulesNames::default().shown;
    let scan = |ms, targets, requires| {
        Some(AcquirePatch {
            scan_ms: Some(ms),
            targets,
            requires,
        })
    };
    let stealth = StealthData {
        delay_ms: 0,
        breaks: Vec::new(),
        speed_max: None,
        requires: AnyOf::default(),
        rider: false,
    };
    let hiding = TypeAdditions {
        stealth: Some(stealth),
        ..TypeAdditions::default()
    };
    let scans = |name: &str| of(name).acquire(&hiding);
    assert_eq!(
        scans("Gunner"),
        scan(266, Some(vec![hostiles.clone()]), Some(shown.clone()))
    );
    assert_eq!(scans("Idle"), scan(2000, None, None));
    // A gunner that does not hide writes no requirement.
    let shown_gunner = of("Gunner").acquire(&TypeAdditions::default());
    assert_eq!(shown_gunner, scan(266, Some(vec![hostiles]), None));
    assert_eq!(scans("Fixed"), None);
    // A dozer scans as any type of `AutoAcquireEnemiesWhenIdle` does, each 2,000 ms by default,
    // as its work holds it from scanning (09-zero-hour.md, A clearer's idle scan).
    assert_eq!(scans("Digger"), scan(2000, None, Some(shown)));
    // A cleanup scans for the hazards each second, 30 frames, hidden or not, though its type
    // scans for no enemy (09-zero-hour.md, An ambulance cleans what its scan finds).
    let hazards = FilterData::parse("enemies:cleanup_hazard").unwrap();
    assert_eq!(scans("Cleaner"), scan(1000, Some(vec![hazards]), None));
    // A missile of a living body flies with its life of 100, the tag of its kind, its armor and
    // its death, kept 100 ms, 3 frames, and nothing else of a unit's, as its deposit; one of no
    // body flies alone.
    let flight = shell_projectile(400);
    let projectile = |name: &str| {
        ImportedType::projectile(
            flight.clone(),
            ini.named(name).unwrap(),
            &ZeroHourRules::default(),
        )
    };
    let mut patriot = lives(100, Some("projectilearmor"), vec!["small_missile"]).into_unit();
    patriot.combat = Some(CombatPatch {
        armor: Some(declared("projectilearmor")),
        on_death: Some(OnDeathData::Ways(vec![DeathWayData {
            weight: NonZeroU32::new(10).unwrap(),
            ..DeathWayData::kept(100)
        }])),
        ..CombatPatch::default()
    });
    let living = ImportedType::Projectile {
        flight: flight.clone(),
        unit: Some(Box::new(patriot)),
    };
    assert_eq!(projectile("Patriot"), Ok(living));
    let alone = ImportedType::Projectile {
        flight: flight.clone(),
        unit: None,
    };
    assert_eq!(projectile("Shell"), Ok(alone));
    assert_eq!(projectile("Shell").unwrap().life(), None);
}

#[test]
fn an_object_sees_by_its_shroud_clearing_range_or_else_its_vision_range() {
    // A scout of both ranges clears the shroud by its `ShroudClearingRange`, and shows itself
    // within its `ShroudRevealToAllRange` of 60.5 unless hiding or constructing; a tank of a
    // `VisionRange` alone, by it, shown to none, as a range of 0 shows nothing; a wall of a range
    // of 0, or of none, sees nothing, nor is shown, of any `ShroudRevealToAllRange`.
    let ini = ObjectIni::of(&["Object Scout
  VisionRange = 125
  ShroudClearingRange = 300
  ShroudRevealToAllRange = 60.5
End
Object Tank
  VisionRange = 150.5
  ShroudRevealToAllRange = 0
End
Object Wall
  VisionRange = 100
  ShroudClearingRange = 0
  ShroudRevealToAllRange = 60
End
Object Rock
End
"]);
    let vision = |name: &str| {
        let object = ini.named(name).unwrap();
        let typed = ImportedType::of(object, &ZeroHourRules::default()).unwrap();
        typed.into_unit().vision
    };
    let sight = |name: &str| vision(name).map(|vision| vision.sight.range());
    assert_eq!(
        ["Scout", "Tank", "Wall", "Rock"].map(sight),
        [
            Some(Num::int(300)),
            Some(Num::int(150) + Num::HALF),
            None,
            None
        ]
    );
    let exposed = FilterData::parse("all:!hiding:!constructing").unwrap();
    let scout = vision("Scout").unwrap().shown.unwrap();
    assert_eq!(scout.range.get(), Num::int(60) + Num::HALF);
    assert_eq!(*scout.requires.filter(), exposed);
    assert_eq!(vision("Tank").unwrap().shown, None);
}

#[test]
fn an_object_gives_its_energy_as_its_power_and_a_powered_one_its_tag_but_no_radar_its_own() {
    // A plant gives 5; a cannon, `POWERED`, takes 3; an object of no energy has no power. A radar
    // made with its object is its upgrade's, no tag of its type (09-zero-hour.md, The radar falls
    // by an upgrade's conflict).
    let ini = ObjectIni::of(&["Object Plant
  EnergyProduction = 5
End
Object Cannon
  KindOf = POWERED
  EnergyProduction = -3
End
Object Granted
  Behavior = GrantUpgradeCreate ModuleTag_09
    UpgradeToGrant = Upgrade_AmericaRadar
  End
  Behavior = RadarUpgrade ModuleTag_19
    TriggeredBy = Upgrade_AmericaRadar
  End
End
"]);
    let rules = ZeroHourRules::default();
    let of = |name: &str| {
        let object = ini.named(name).unwrap();
        ImportedType::of(object, &rules).unwrap().into_unit()
    };
    let power = |value: i64| {
        let flat = StatValue::flat(Num::int(value));
        StatsData::from([(rules.names.power.clone(), flat)])
    };
    let [plant, cannon, granted] = ["Plant", "Cannon", "Granted"].map(of);
    assert_eq!((plant.stats, plant.tags), (power(5), None));
    assert_eq!(
        (cannon.stats, cannon.tags),
        (power(-3), Some(TypeTagsData(vec![declared("powered")])))
    );
    assert_eq!((granted.stats, granted.tags), (StatsData::default(), None));
}

/// A tank of an AI module that drives and sees 150, one alike that is `IMMOBILE`, and one of no AI
/// module.
const ANSWERING: &str = "Object Tank
  Locomotor = SET_NORMAL TankTreads
  Behavior = AIUpdateInterface ModuleTag_01
  End
  VisionRange = 150.0
  Geometry = CYLINDER
  GeometryMajorRadius = 5.0
End
Object Fixed
  KindOf = IMMOBILE
  Locomotor = SET_NORMAL TankTreads
  Behavior = AIUpdateInterface ModuleTag_01
  End
  VisionRange = 150.0
  Geometry = CYLINDER
  GeometryMajorRadius = 5.0
End
Object Mindless
  Locomotor = SET_NORMAL TankTreads
  VisionRange = 150.0
  Geometry = CYLINDER
  GeometryMajorRadius = 5.0
End
";

#[test]
fn a_type_of_an_ai_module_that_drives_retaliates_by_its_vision_range() {
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[ANSWERING]))
    };
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    let of = |rules: &ZeroHourRules, name: &str| {
        let object = rules.objects.named(name).unwrap();
        ImportedType::of(object, rules)
            .unwrap()
            .retaliate()
            .cloned()
    };
    // No factor of `AIData`, no retaliation.
    assert_eq!(of(&rules, "Tank"), None);
    // The tank's leash is 1.8 of its watch, and its target's reach 1.8 + 2.2 = 4 of it, each of
    // the game's `f32`; an immobile one and one of no AI module answer none.
    rules.ai.read(AI_DATA.as_bytes()).unwrap();
    let [inner, outer] = [1.8_f32, 2.2].map(|ratio| game_float::to_num(ratio).unwrap());
    let tank = RetaliatePatch {
        leash: Some(inner),
        reach: Some(inner + outer),
    };
    assert_eq!(of(&rules, "Tank"), Some(tank));
    assert_eq!(of(&rules, "Fixed"), None);
    assert_eq!(of(&rules, "Mindless"), None);
}

#[test]
fn a_walker_of_a_wander_module_wanders_5_to_50_east_and_north_and_one_of_no_collision_has_no_body()
{
    // A segment of a `WanderAIUpdate` that drives wanders 5 to 50 on `x`, and 5 to 50 north, the
    // engine's −50 to −5 on `z`; a post of one that does not drive, and a tank of none, wander
    // not. The segment, of `NO_COLLIDE`, walks of no body, the tank of its circle of 5, 1 high by
    // default.
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&["Object Segment
  KindOf = NO_COLLIDE UNATTACKABLE
  Locomotor = SET_NORMAL TankTreads
  Behavior = WanderAIUpdate ModuleTag_01
  End
  Geometry = CYLINDER
  GeometryMajorRadius = 5.0
End
Object Post
  Behavior = WanderAIUpdate ModuleTag_01
  End
End
Object Tank
  Locomotor = SET_NORMAL TankTreads
  Geometry = CYLINDER
  GeometryMajorRadius = 5.0
End
"]));
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    let wander = |name: &str| {
        let object = rules.objects.named(name).unwrap();
        ImportedType::of(object, &rules).unwrap().into_unit().wander
    };
    let range = |low, high| WanderRange::new(low, high).unwrap();
    assert_eq!(
        wander("Segment"),
        Some(WanderData {
            x: range(5, 50),
            z: range(-50, -5),
        })
    );
    assert_eq!(wander("Post"), None);
    assert_eq!(wander("Tank"), None);
    let walker = |name: &str| {
        let object = rules.objects.named(name).unwrap();
        let unit = ImportedType::of(object, &rules).unwrap().into_unit();
        (unit.collision, unit.navigation.is_some())
    };
    assert_eq!(walker("Segment"), (None, true));
    let circle = BodyShape::circle(Num::int(5)).unwrap();
    let body = Some(CollisionData {
        shape: circle.raised(Num::ONE).unwrap(),
        layer: None,
    });
    assert_eq!(walker("Tank"), (body, true));
}

#[test]
fn an_objects_crush_levels_become_tags_a_driver_crushes_its_levels_and_a_felled_one_topples() {
    // A crusher of 2 that drives crushes the enemies of `crushable_2`, and, crushable at 2, holds
    // the tags of the levels above, 3 and 4; a soldier crushable at 0, which a poison hurts, holds
    // `poisonable` and those of 1 to 4, a palm crushable at 1 those of 2 to 4, and a squish every
    // level's, a sedan of a set of `CARBOMB` `car_bombable`, a dozer of a set of
    // `MINE_CLEARING_DETAIL` that set's condition, which it holds for good; a statue of no level
    // holds none and a wall crushable at 4 none, as no crusher passes 4. A crusher that stands
    // crushes nothing, and one of level 5 passes the tags the rules package says.
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&["Object Crusader
  Locomotor = SET_NORMAL TankTreads
  CrusherLevel = 2
  CrushableLevel = 2
  Geometry = CYLINDER
  GeometryMajorRadius = 5.0
End
Object Ranger
  CrushableLevel = 0
  Behavior = PoisonedBehavior ModuleTag_01
    PoisonDamageInterval = 100
    PoisonDuration = 3000
  End
End
Object Palm
  CrushableLevel = 1
End
Object Sedan
  WeaponSet
    Conditions = None
  End
  WeaponSet
    Conditions = CARBOMB
    Weapon = PRIMARY CarBomb
  End
End
Object Dozer
  WeaponSet
    Conditions = MINE_CLEARING_DETAIL
    Weapon = PRIMARY Disarm
  End
End
Object Squished
  CrushableLevel = 3
  Behavior = SquishCollide ModuleTag_01
  End
End
Object Statue
End
Object Wall
  CrushableLevel = 4
End
Object Standing
  CrusherLevel = 2
End
Object Train
  Locomotor = SET_NORMAL TankTreads
  CrusherLevel = 5
End
Object Tree
  CrushableLevel = 1
  Behavior = ToppleUpdate ModuleTag_08
    StumpName = TreeSpruceStump
  End
  Behavior = SlowDeathBehavior ModuleTag_09
    DeathTypes = NONE +TOPPLED
    DestructionDelay = 20000
  End
  Behavior = SlowDeathBehavior ModuleTag_10
    DestructionDelay = 3000
  End
End
Object Highlander
  Body = HighlanderBody ModuleTag_02
    MaxHealth = 50.0
  End
  Behavior = ToppleUpdate ModuleTag_03
  End
  Behavior = FlammableUpdate ModuleTag_05
  End
  Behavior = SlowDeathBehavior ModuleTag_04
    DeathTypes = NONE +TOPPLED
    DestructionDelay = 20000
  End
End
Object Immortal
  Body = ImmortalBody ModuleTag_02
    MaxHealth = 30.0
  End
  Behavior = ToppleUpdate ModuleTag_03
  End
  Behavior = SlowDeathBehavior ModuleTag_04
    DeathTypes = NONE +TOPPLED
    DestructionDelay = 20000
  End
End
Object Lamp
  Body = ActiveBody ModuleTag_02
    MaxHealth = 100.0
  End
  Behavior = ToppleUpdate ModuleTag_03
  End
  Behavior = SlowDeathBehavior ModuleTag_04
    DeathTypes = NONE +TOPPLED
    DestructionDelay = 20000
  End
End
Object Fence
  KindOf = IMMOBILE CLEARED_BY_BUILD
  FenceWidth = 27.35
  Body = ActiveBody ModuleTag_02
    MaxHealth = 1.0
  End
  Behavior = ToppleUpdate ModuleTag_03
    ToppleLeftOrRightOnly = Yes
  End
  Behavior = SlowDeathBehavior ModuleTag_04
    DeathTypes = NONE +TOPPLED
    DestructionDelay = 10000
  End
End
Object Post
  Behavior = ToppleUpdate ModuleTag_03
  End
  Behavior = SlowDeathBehavior ModuleTag_04
    DeathTypes = ALL -TOPPLED
    DestructionDelay = 20000
  End
End
Object House
  Body = StructureBody ModuleTag_02
    MaxHealth = 100.0
  End
  GeometryHeight = 225.0
  Behavior = SlowDeathBehavior ModuleTag_03
    DestructionDelay = 3000
  End
  Behavior = StructureCollapseUpdate ModuleTag_04
    MinCollapseDelay = 500
    MaxCollapseDelay = 1000
    CollapseDamping = 0.5
  End
End
Object Shack
  Body = StructureBody ModuleTag_02
    MaxHealth = 100.0
  End
  Behavior = SlowDeathBehavior ModuleTag_03
    DestructionDelay = 3000
  End
End
Object Hut
  Body = StructureBody ModuleTag_02
    MaxHealth = 100.0
  End
  Behavior = SlowDeathBehavior ModuleTag_03
    DeathTypes = NONE +CRUSHED
    ExemptStatus = UNDER_CONSTRUCTION
    ProbabilityModifier = 5
    ModifierBonusPerOverkillPercent = 20%
    DestructionDelay = 1000
    DestructionDelayVariance = 500
  End
  Behavior = SlowDeathBehavior ModuleTag_04
    RequiredStatus = SOLD
  End
  Behavior = SlowDeathBehavior ModuleTag_05
    ProbabilityModifier = 0
    DestructionDelay = 2000
  End
End
Object Cottage
  KindOf = STRUCTURE
  Geometry = CYLINDER
  GeometryMajorRadius = 9.0
  Body = StructureBody ModuleTag_02
    MaxHealth = 100.0
  End
  Behavior = GarrisonContain ModuleTag_03
  End
End
ObjectReskin Barn Cottage
End
Object Depot
  KindOf = STRUCTURE
  Geometry = CYLINDER
  GeometryMajorRadius = 9.0
  Body = StructureBody ModuleTag_02
    MaxHealth = 100.0
  End
  Behavior = SlowDeathBehavior ModuleTag_03
    DestructionDelay = 3000
  End
End
Object Kiosk
  KindOf = STRUCTURE
  Geometry = CYLINDER
  GeometryMajorRadius = 9.0
  Body = StructureBody ModuleTag_02
    MaxHealth = 100.0
  End
End
Object Sign
  KindOf = STRUCTURE
  GeometryIsSmall = Yes
  Body = StructureBody ModuleTag_02
    MaxHealth = 100.0
  End
  Behavior = KeepObjectDie ModuleTag_03
  End
End
Object Bomb
  Geometry = CYLINDER
  GeometryMajorRadius = 9.0
  Body = ActiveBody ModuleTag_02
    MaxHealth = 100.0
  End
  Behavior = FXListDie ModuleTag_03
  End
End
"]));
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    let of = |name: &str| ImportedType::of(rules.objects.named(name).unwrap(), &rules);
    let tags = |name: &str| {
        let tags = of(name).unwrap().into_unit().tags;
        tags.map_or_else(Vec::new, |tags| tags.0)
    };
    let levels = |levels: &[u8]| -> Vec<DeclaredName> {
        levels
            .iter()
            .map(|level| declared(&format!("crushable_{level}")))
            .collect()
    };
    let crusader = of("Crusader").unwrap().into_unit();
    assert_eq!(
        crusader.crush,
        Some(CrushData {
            crushes: FilterData::parse("enemies:crushable_2").unwrap(),
            action: declared("crush"),
        })
    );
    assert_eq!(tags("Crusader"), levels(&[3, 4]));
    let mut ranger = vec![declared("poisonable")];
    ranger.extend(levels(&[1, 2, 3, 4]));
    assert_eq!(tags("Ranger"), ranger);
    assert_eq!(tags("Palm"), levels(&[2, 3, 4]));
    assert_eq!(tags("Sedan"), vec![declared("car_bombable")]);
    assert_eq!(tags("Dozer"), vec![declared("set_mine_clearing_detail")]);
    assert_eq!(tags("Squished"), levels(&[1, 2, 3, 4]));
    assert_eq!(tags("Statue"), levels(&[]));
    // A highlander tree of a `FlammableUpdate` is `flammable`, which a fire's spread lights
    // (09-zero-hour.md, A fire spreads by a timer); it, a lamp and a fence, each felled, hold the
    // tags of 2 to 4, as any crusher above 1 fells them, crushable at no level; a post that no
    // death keeps felled holds none.
    let mut highlander = vec![declared("flammable")];
    highlander.extend(levels(&[2, 3, 4]));
    assert_eq!(tags("Highlander"), highlander);
    assert_eq!(tags("Lamp"), levels(&[2, 3, 4]));
    assert_eq!(tags("Post"), levels(&[]));
    assert_eq!(tags("Wall"), levels(&[]));
    assert_eq!(of("Standing").unwrap().into_unit().crush, None);
    assert_eq!(of("Train"), Err(TypeError::CrushLevel));
    // A tree of no life lies by its slow death of `TOPPLED`, 20,000 ms, not its normal death's
    // 3,000, and so does a highlander's, whose 50 health no damage takes below 1 but an
    // unresistable one, an immortal's, whose 30 none takes below 1, and a lamp's, of another
    // life; a fence of `ToppleLeftOrRightOnly` lies its 10,000 ms, falling to its sides, and a
    // crusher walks through its body; a post of no slow death of `TOPPLED` topples not.
    let topple = |name: &str| of(name).unwrap().into_unit().topple;
    let lies = |keep_ms| {
        Some(ToppleData {
            keep_ms,
            sideways: false,
        })
    };
    assert_eq!(topple("Tree"), lies(20_000));
    assert_eq!(topple("Highlander"), lies(20_000));
    let highlander = of("Highlander").unwrap().into_unit();
    assert_eq!(highlander.life, Some(Num::int(50)));
    assert_eq!(
        highlander.undying,
        Some(UndyingData {
            floor: Num::ONE,
            lethal: vec![declared("unresistable")],
        })
    );
    assert_eq!(topple("Immortal"), lies(20_000));
    let immortal = of("Immortal").unwrap().into_unit();
    assert_eq!(immortal.life, Some(Num::int(30)));
    assert_eq!(
        immortal.undying,
        Some(UndyingData {
            floor: Num::ONE,
            lethal: Vec::new(),
        })
    );
    assert_eq!(of("Lamp").unwrap().into_unit().undying, None);
    assert_eq!(topple("Lamp"), lies(20_000));
    assert_eq!(
        topple("Fence"),
        Some(ToppleData {
            keep_ms: 10_000,
            sideways: true,
        })
    );
    assert_eq!(tags("Fence"), {
        let mut fence = vec![declared("cleared_by_build"), declared("wall")];
        fence.extend(levels(&[2, 3, 4]));
        fence
    });
    assert!(of("Fence").unwrap().into_unit().trampled);
    assert!(!of("Lamp").unwrap().into_unit().trampled);
    assert_eq!(topple("Post"), None);
    assert_eq!(topple("Ranger"), None);
    // A collapse keeps its house from its longest delay, 1,000 ms, until its 225 high are under
    // the ground at the game's gravity of 900 a second squared less its damping of 0.5, 450:
    // √(2 × 225 / 450) = 1 s more, 2,000 ms, past its slow death's 3,000; a shack of none keeps
    // its slow death's.
    let kept = |name: &str| {
        let combat = of(name).unwrap().into_unit().combat.unwrap();
        combat.on_death.unwrap()
    };
    // Each of the slow death's default weight, 10.
    let ms = |ms| {
        OnDeathData::Ways(vec![DeathWayData {
            weight: NonZeroU32::new(10).unwrap(),
            ..DeathWayData::kept(ms)
        }])
    };
    assert_eq!(kept("House"), ms(2000));
    assert_eq!(kept("Shack"), ms(3000));
    // A hut's crush, but of a site, of weight 5 and 20 hundredths for each whole most life of
    // overkill, kept 1,000 ms and up to 500 more, 30 and 15 frames; its way of a sale it never
    // holds left; and one of every death of weight 0, at least 1, kept 2,000 ms.
    let site = FilterTag {
        name: rules.names.constructing.clone(),
        negated: true,
    };
    let crush = DeathWayData {
        deaths: vec![declared("crushed")],
        when: Some(TagFilterData::new([site])),
        weight: NonZeroU32::new(5).unwrap(),
        overkill_percent: Num::int(20),
        keep_ms: 1000,
        spread_ms: 500,
    };
    let ways = OnDeathData::Ways(vec![crush, DeathWayData::kept(2000)]);
    assert_eq!(kept("Hut"), ways);
    // A cottage no die module of which destroys it, and its reskin, stay dead as rubble, the
    // ground of a depot too while its slow death keeps it; a kiosk of no die module goes at once
    // with its body, a small sign, of no body, stays and leaves no ground, and a bomb its die
    // modules leave goes, as no structure.
    let rubble = Some(RemainsData(declared("rubble")));
    let left = |name: &str| {
        let unit = of(name).unwrap().into_unit();
        (unit.combat.unwrap().on_death, unit.remains)
    };
    for name in ["Cottage", "Barn"] {
        assert_eq!(left(name), (Some(OnDeathData::Stay), rubble.clone()));
    }
    assert_eq!(left("Depot"), (Some(ms(3000)), rubble));
    assert_eq!(left("Kiosk"), (None, None));
    assert_eq!(left("Sign"), (Some(OnDeathData::Stay), None));
    assert_eq!(left("Bomb"), (None, None));
}

#[test]
fn a_trains_engine_and_cars_run_on_rails_as_their_boxes_and_kill_what_they_run_over() {
    // An engine of `SpeedMax` 5 a frame, 150 a second, which gains 0.02 a frame each frame, 18 a
    // second squared, and then a half of its speed, leaves a station at 0.05 a frame, 1.5 a second,
    // stands below 0.1, 3 a second, and loses a quarter of its speed a frame braking and a half
    // coasting; it waits 10 s. Of its box's half length 40 and half width 10, 80 by 20. It runs
    // over a faction's buildings at any speed, and all that is no building from 30 a second on. A
    // car of no line of its module has the module's own friction, 1 less 0.97, and runs over the
    // buildings alone. A train's ornament of no such module stands as no body.
    let rules = ZeroHourRules::of_objects(ObjectIni::of(&["Object Engine
  Geometry = BOX
  GeometryMajorRadius = 40.0
  GeometryMinorRadius = 10.0
  GeometryHeight = 20.0
  Behavior = RailroadBehavior ModuleTag_01
    IsLocomotive = Yes
    SpeedMax = 5
    KillSpeedMin = 1
    Acceleration = 1.5
    Braking = 0.75
    Friction = 0.5
    WaitAtStationTime = 10000
    CarriageTemplateName = Car
    RunningSound = TrainRunningLoop
    WhistleSound = TrainWhistle
    ClicketyClackSound = TrainClicketyClack
  End
End
Object Car
  Geometry = BOX
  GeometryMajorRadius = 40.0
  GeometryMinorRadius = 10.0
  GeometryHeight = 20.0
  Behavior = RailroadBehavior ModuleTag_01
  End
End
Object Ornament
  Geometry = BOX
  GeometryMajorRadius = 40.0
  GeometryMinorRadius = 10.0
  GeometryHeight = 20.0
End
"]));
    let of = |name: &str| {
        let object = rules.objects.named(name).unwrap();
        ImportedType::of(object, &rules).unwrap().into_unit()
    };
    let strike = |units: &str, speed: i64| RailStrikeData {
        units: vec![FilterData::parse(units).unwrap()],
        speed: Num::int(speed),
        action: declared("run_over"),
    };
    let buildings = strike("all:faction_structure", 0);
    let third = game_float::to_num(0.1 * 30.0).unwrap();
    let engine = of("Engine");
    // Its module's sounds, which its look plays.
    let railroad = rules.objects.named("Engine").unwrap().railroad().unwrap();
    let sounds = [&railroad.running, &railroad.whistle, &railroad.clack];
    assert_eq!(
        sounds.map(Option::as_deref),
        [
            Some("TrainRunningLoop"),
            Some("TrainWhistle"),
            Some("TrainClicketyClack")
        ]
    );
    assert_eq!(
        engine.railcar,
        Some(RailcarData {
            friction: Num::HALF,
            rest_speed: third,
            engine: Some(RailEngineData {
                speed: Num::int(150),
                acceleration: game_float::to_num(0.02 * 30.0 * 30.0).unwrap(),
                growth: Num::HALF,
                start_speed: game_float::to_num(0.05 * 30.0).unwrap(),
                braking: Num::QUARTER,
                wait_ms: 10_000,
                leaves: Some(TagFilterData::new([FilterTag {
                    name: declared("train_held"),
                    negated: true,
                }])),
            }),
            strikes: vec![buildings.clone(), strike("all:!structure", 30)],
        })
    );
    let shape = BodyShape::box_sized([80, 20].map(Num::int)).unwrap();
    let body = Some(CollisionData {
        shape: shape.raised(Num::int(20)).unwrap(),
        layer: None,
    });
    assert_eq!(engine.collision, body);
    let car = of("Car");
    assert_eq!(car.collision, body);
    assert_eq!(
        car.railcar,
        Some(RailcarData {
            friction: Num::ONE - game_float::to_num(0.97).unwrap(),
            rest_speed: third,
            engine: None,
            strikes: vec![buildings],
        })
    );
    let ornament = of("Ornament");
    assert_eq!((ornament.collision, ornament.railcar), (None, None));
}
