use campfire_stats::StatValue;

use super::*;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::types::imported_type::ImportedType;

/// The release game's locomotors of a Crusader, a Humvee and a Ranger, as the research reads them.
const LOCOMOTORS: &str = "Locomotor CrusaderLocomotor
  Surfaces = GROUND RUBBLE
  Speed = 30
  SpeedDamaged = 25
  TurnRate = 180
  Acceleration = 1000
  Braking = 1000
  MinTurnSpeed = 0
  Appearance = TREADS
End
Locomotor HumveeLocomotor
  Surfaces = GROUND RUBBLE
  Speed = 60
  SpeedDamaged = 30
  TurnRate = 180
  Acceleration = 1000
  Braking = 1000
  MinTurnSpeed = 20
  TurnPivotOffset = -0.33
  CanMoveBackwards = Yes
  Appearance = FOUR_WHEELS
End
Locomotor BasicHumanLocomotor
  Surfaces = GROUND RUBBLE
  Speed = 20
  SpeedDamaged = 10
  TurnRate = 500
  Acceleration = 100
  Braking = 100
  Appearance = TWO_LEGS
End
";

/// Objects of those locomotors: the Humvee a box of half extents 9 and 12, of a bounding circle of
/// 15, losing 3 of its lateral velocity a second.
const OBJECTS: &str = "Object Crusader
  Locomotor = SET_NORMAL CrusaderLocomotor
  Geometry = BOX
  GeometryMajorRadius = 12.0
  GeometryMinorRadius = 8.0
End
Object Humvee
  Locomotor = SET_NORMAL HumveeLocomotor
  Geometry = BOX
  GeometryMajorRadius = 9.0
  GeometryMinorRadius = 12.0
  Behavior = PhysicsBehavior ModuleTag_01
    LateralFriction = 3.0
  End
End
Object Ranger
  Locomotor = SET_NORMAL BasicHumanLocomotor
  Geometry = CYLINDER
  GeometryMajorRadius = 10.0
End
";

#[test]
fn a_mover_takes_its_locomotors_numbers_and_its_hurt_shares_a_modifier_by_its_change() {
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]))
    };
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    rules.game_data.really_damaged_threshold = 0.35;
    let of = |name: &str| ImportedType::of(rules.objects.named(name).unwrap(), &rules);
    let [crusader, humvee, ranger] = ["Crusader", "Humvee", "Ranger"].map(|name| of(name).unwrap());
    let mover = |imported: &ImportedType| *imported.mover().unwrap();
    // The threshold is the game's `f32`, to the nearest billionth: 0.35 is 0.349999994…, and
    // 0.1, of a second set of rules, 0.100000001…, not its decimal text's 0.1.
    let below = Share::billionths(349_999_994).unwrap();
    let mut tenth = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]))
    };
    tenth.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    tenth.game_data.really_damaged_threshold = 0.1;
    let crusader_at_a_tenth = ImportedType::of(tenth.objects.named("Crusader").unwrap(), &tenth);
    let hurt_at_a_tenth = crusader_at_a_tenth.unwrap().mover().unwrap().hurt;
    assert_eq!(
        hurt_at_a_tenth.map(|hurt| hurt.below),
        Share::billionths(100_000_001)
    );
    let hurt = |speed: i64| {
        Some(MoverHurt {
            below,
            change: MoverChange {
                speed: Num::int(speed),
                ..MoverChange::NONE
            },
        })
    };
    // The Crusader's treads: braking 1,000, turning at no least speed, of no pivot, the default
    // friction, 0.15 to the bit; five major radii, 60 m, for a three-point turn no tread makes;
    // hurt by 25 − 30 = −5 at 0.35 of its life.
    assert_eq!(
        mover(&crusader),
        ImportedMover {
            locomotor: ZeroHourLocomotor {
                three_point: Num::int(60),
                ..ZeroHourLocomotor::of(LocomotorAppearance::Treads, Num::int(1000))
            },
            acceleration: Num::int(1000),
            hurt: hurt(-5),
            attack: None,
            home: None,
        }
    );
    // The Humvee's wheels: turning at 20 at least, backing, three points past 5 × 9 = 45 m; its
    // pivot −0.33 of its radius of 15, in `f32` −0.33000001 × 15 = −4.9500002861…, exactly
    // −83,047,224 · 2⁻²⁴; its friction 3 a second times the `f32` of 1 / 30, 0.1000000089…, to
    // the nearest bit 1,677,722 · 2⁻²⁴; hurt by 30 − 60 = −30.
    assert_eq!(
        mover(&humvee),
        ImportedMover {
            locomotor: ZeroHourLocomotor {
                min_turn_speed: Num::int(20),
                pivot: Num::from_bits(-83_047_224),
                backwards: true,
                three_point: Num::int(45),
                lateral_friction: Num::from_bits(1_677_722),
                ..ZeroHourLocomotor::of(LocomotorAppearance::FourWheels, Num::int(1000))
            },
            acceleration: Num::int(1000),
            hurt: hurt(-30),
            attack: None,
            home: None,
        }
    );
    // The Ranger's legs: braking 100; its turning speed the template's `BIGNUM`, 99,999 a frame,
    // past the world's bound, so the bound; hurt by 10 − 20 = −10.
    assert_eq!(
        mover(&ranger),
        ImportedMover {
            locomotor: ZeroHourLocomotor {
                min_turn_speed: Vec3::BOUND,
                three_point: Num::int(50),
                ..ZeroHourLocomotor::of(LocomotorAppearance::TwoLegs, Num::int(100))
            },
            acceleration: Num::int(100),
            hurt: hurt(-10),
            attack: None,
            home: None,
        }
    );
    // A mover's acceleration is a stat of its type, beside its speed and turn rate.
    assert_eq!(
        crusader
            .stats()
            .value(&Stat::Engine(EngineStat::Acceleration)),
        Some(StatValue::flat(Num::int(1000)))
    );
    // One modifier for each change, in the changes' order: the Humvee's −30 first, the Ranger's
    // −10, then the Crusader's −5; each adds its change to `move_speed` alone, and each type's
    // `hurt` names its own.
    let mut modifiers = ModeModifiers::default();
    let hurt = [&crusader, &humvee, &ranger].map(mover);
    let movers = MoverImport::of(hurt.iter(), &mut modifiers).unwrap();
    let adds = |speed: i64| {
        let speed = Number::from(Num::int(speed));
        ImportedModifier::adding([(Stat::Engine(EngineStat::MoveSpeed), speed)])
    };
    let name = |at: u8| DeclaredName::new(&format!("really_damaged_{at}")).unwrap();
    let given: Vec<_> = modifiers.iter().collect();
    assert_eq!(
        given,
        [
            (&name(1), &adds(-30)),
            (&name(2), &adds(-10)),
            (&name(3), &adds(-5))
        ]
    );
    // A name another stage gave is refused.
    let mut taken = ModeModifiers::default();
    let level = ModifierSource::Level;
    taken.insert(level, name(2), adds(-10)).unwrap();
    assert_eq!(
        MoverImport::of(hurt.iter(), &mut taken),
        Err(ModifierClash {
            name: name(2),
            first: level,
            second: ModifierSource::Hurt,
        })
    );
    let named = |imported: &ImportedType| movers.hurt(imported.mover().unwrap()).unwrap();
    assert_eq!(
        named(&humvee),
        UpgradeData {
            triggers: Vec::new(),
            all: false,
            sources: NonZeroU32::MIN,
            conflicts: Vec::new(),
            when: None,
            below: Some(below),
            stays: false,
            modifier: name(1),
        }
    );
    assert_eq!(named(&crusader).modifier, name(3));
}

#[test]
fn a_locomotor_of_no_movers_appearance_or_no_damaged_change_gives_no_mover_or_no_hurt() {
    let locomotors = "Locomotor Even
  Surfaces = GROUND
  Speed = 20
  TurnRate = 90
  Appearance = TREADS
End
Locomotor Climbing
  Surfaces = GROUND CLIFF
  Speed = 20
  Appearance = CLIMBER
End
";
    let objects = "Object Even
  Locomotor = SET_NORMAL Even
  Geometry = CYLINDER
  GeometryMajorRadius = 1.0
End
Object Climber
  Locomotor = SET_NORMAL Climbing
  Geometry = CYLINDER
  GeometryMajorRadius = 1.0
End
";
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[objects]))
    };
    rules.locomotors.read(locomotors.as_bytes()).unwrap();
    let of = |name: &str| ImportedType::of(rules.objects.named(name).unwrap(), &rules);
    // Its damaged numbers its own: a mover of no hurt, and none in the modifiers.
    let even = of("Even").unwrap();
    assert_eq!(even.mover().unwrap().hurt, None);
    let mut modifiers = ModeModifiers::default();
    MoverImport::of(even.mover(), &mut modifiers).unwrap();
    assert_eq!(modifiers.iter().len(), 0);
    // A climber steps as the engine's walkers do.
    let climber = of("Climber").unwrap();
    assert_eq!(climber.mover(), None);
    assert!(
        !climber
            .stats()
            .declares(&Stat::Engine(EngineStat::Acceleration))
    );
}

#[test]
fn a_jets_attack_and_way_home_sets_hold_their_locomotors_and_change_its_stats_by_tag() {
    // The Aurora's three wings, of the release game's numbers, and a set of another appearance.
    let locomotors = "Locomotor Wings
  Surfaces = AIR
  Speed = 180
  SpeedDamaged = 120
  MinSpeed = 60
  TurnRate = 180
  TurnRateDamaged = 90
  Acceleration = 180
  AccelerationDamaged = 120
  Braking = 10
  MinTurnSpeed = 120
  CirclingRadius = 100
  Lift = 120
  PreferredHeight = 100
  Appearance = WINGS
End
Locomotor Supersonic
  Surfaces = AIR
  Speed = 480
  SpeedDamaged = 240
  MinSpeed = 60
  TurnRate = 180
  TurnRateDamaged = 90
  Acceleration = 480
  AccelerationDamaged = 240
  Braking = 10
  MinTurnSpeed = 180
  CirclingRadius = 100
  Lift = 120
  PreferredHeight = 100
  Appearance = WINGS
End
Locomotor Sluggish
  Surfaces = AIR
  Speed = 150
  SpeedDamaged = 100
  MinSpeed = 100
  TurnRate = 90
  TurnRateDamaged = 60
  Acceleration = 90
  AccelerationDamaged = 60
  Braking = 90
  MinTurnSpeed = 60
  CirclingRadius = 100
  Lift = 120
  PreferredHeight = 100
  Appearance = WINGS
End
Locomotor Rotors
  Surfaces = AIR
  Speed = 480
  Braking = 10
  Appearance = HOVER
End
Locomotor Taxi
  Surfaces = GROUND
  Speed = 50
  Appearance = TREADS
End
";
    let jet = |name: &str, attack: &str, home: &str| {
        format!(
            "Object {name}
  KindOf = VEHICLE AIRCRAFT
  Locomotor = SET_NORMAL Wings
  Locomotor = SET_SUPERSONIC Supersonic
  Locomotor = SET_SLUGGISH Sluggish
  Locomotor = SET_PANIC Rotors
  Locomotor = SET_TAXIING Taxi
  Behavior = JetAIUpdate ModuleTag_01
    AttackLocomotorType = {attack}
    AttackLocomotorPersistTime = 100
    ReturnForAmmoLocomotorType = {home}
  End
  Geometry = CYLINDER
  GeometryMajorRadius = 6.5
End
"
        )
    };
    let objects = [
        jet("Aurora", "SET_SUPERSONIC", "SET_SLUGGISH"),
        jet("Plain", "SET_NORMAL", "SET_WANDER"),
        jet("Bent", "SET_PANIC", "SET_NORMAL"),
    ]
    .concat();
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[&objects]))
    };
    rules.locomotors.read(locomotors.as_bytes()).unwrap();
    rules.game_data.really_damaged_threshold = 0.35;
    rules.game_data.gravity = -64.0;
    let of = |name: &str| ImportedType::of(rules.objects.named(name).unwrap(), &rules);
    let aurora = of("Aurora").unwrap();
    let mover = aurora.mover().unwrap();
    // Its supersonic set brakes at 10 and turns at least at 180; its sluggish one brakes at 90,
    // flies at least at 100 and turns at least at 60.
    let set = |braking: i64, min_speed: i64, min_turn_speed: i64| LocomotorSet {
        braking: Num::int(braking),
        min_speed: Num::int(min_speed),
        min_turn_speed: Num::int(min_turn_speed),
    };
    assert_eq!(mover.locomotor.attack, Some(set(10, 60, 180)));
    assert_eq!(mover.locomotor.home, Some(set(90, 100, 60)));
    let change = |speed: i64, turn_rate: i64, acceleration: i64| MoverChange {
        speed: Num::int(speed),
        turn_rate: Num::int(turn_rate),
        acceleration: Num::int(acceleration),
    };
    let below = Share::billionths(349_999_994).unwrap();
    let hurt = |change| Some(MoverHurt { below, change });
    // Its own hurt changes it by 120 − 180, 90 − 180 and 120 − 180. Supersonic, it gains 480 −
    // 180 in speed and acceleration, and hurt the supersonic damaged 240 less its own hurt and
    // the gain, 240 − 120 − 300 = −180, so hurt and supersonic it flies at 240 exactly. Sluggish,
    // it changes by 150 − 180, 90 − 180 and 90 − 180, and hurt by the sluggish damaged 100, 60
    // and 60 less the rest: 100 − 150 + 60 = 10, 60 − 90 + 90 = 60 and 60 − 90 + 60 = 30.
    assert_eq!(mover.hurt, hurt(change(-60, -90, -60)));
    assert_eq!(
        mover.attack,
        Some(SetChange {
            moving: Some(change(300, 0, 300)),
            hurt: hurt(change(-180, 0, -180)),
        })
    );
    assert_eq!(
        mover.home,
        Some(SetChange {
            moving: Some(change(-30, -90, -90)),
            hurt: hurt(change(10, 60, 30)),
        })
    );
    // Its sortie keeps the attack's set its persist's 3 frames, 100 ms, and flies home sluggish.
    let sortie = aurora.sortie().unwrap();
    assert_eq!(
        (sortie.attack_drive_ms, sortie.home_drive),
        (Some(100), true)
    );
    // A set of `SET_NORMAL`, or of no locomotor, is none, and a sortie of neither drives by
    // none; a set of another appearance than its own the engine's sets do not hold.
    let plain = of("Plain").unwrap();
    assert_eq!(
        (plain.mover().unwrap().attack, plain.mover().unwrap().home),
        (None, None)
    );
    let sortie = plain.sortie().unwrap();
    assert_eq!((sortie.attack_drive_ms, sortie.home_drive), (None, false));
    assert_eq!(of("Bent"), Err(TypeError::Locomotor));
    // Each change is one modifier of the drive sets, in the changes' order, and each set gives
    // its type an entry of its change while its unit holds the set's tag, and one of its hurt's
    // while it also is hurt.
    let mut modifiers = ModeModifiers::default();
    let movers = MoverImport::of([mover], &mut modifiers).unwrap();
    let name = |name: &str| DeclaredName::new(name).unwrap();
    let given: Vec<&DeclaredName> = modifiers.iter().map(|(name, _)| name).collect();
    let drive = |at: u8| name(&format!("drive_set_{at}"));
    assert_eq!(
        given,
        [
            &drive(1),
            &drive(2),
            &drive(3),
            &drive(4),
            &name("really_damaged_1")
        ]
    );
    let entry = |tag: &str, below, modifier| UpgradeData {
        triggers: Vec::new(),
        all: false,
        sources: NonZeroU32::MIN,
        conflicts: Vec::new(),
        when: Some(TagFilterData::new([FilterTag {
            name: name(tag),
            negated: false,
        }])),
        below,
        stays: false,
        modifier,
    };
    assert_eq!(
        movers.drives(mover),
        [
            entry("attack_drive", None, drive(4)),
            entry("attack_drive", Some(below), drive(1)),
            entry("home_drive", None, drive(2)),
            entry("home_drive", Some(below), drive(3)),
        ]
    );
}
