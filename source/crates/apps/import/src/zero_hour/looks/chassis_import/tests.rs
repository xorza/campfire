use campfire_math::Num;

use super::*;
use crate::zero_hour::format::ini::object_ini::ObjectFiles;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::samples::declared;

/// A tank, a boxed car, a round bike, a helicopter, a still car and a soldier, each of its own
/// normal locomotor, the helicopter's after a soldier's, a tank of no look, a tank whose pitch
/// stiffness no `Num` holds, three missiles: one that wobbles and spins, one that spins and one
/// that does neither, a jeep of no locomotor, of two chassis, a car of its own box and a bike,
/// and three floats: a boat of wheels, a raft of wheels that lifts it onto the water, and a buoy
/// of no locomotor.
const OBJECTS: &str = "Object Tank
  Locomotor = SET_NORMAL Treads
End
Object Car
  Geometry = BOX
  GeometryMajorRadius = 12
  GeometryMinorRadius = 6
  Locomotor = SET_NORMAL Wheels
End
Object Bike
  Geometry = CYLINDER
  GeometryMajorRadius = 5
  GeometryMinorRadius = 2
  Locomotor = SET_NORMAL Bike
End
Object Heli
  Locomotor = SET_NORMAL Legs Rotors
End
Object Parked
  Locomotor = SET_NORMAL Still
End
Object Soldier
  Locomotor = SET_NORMAL Legs
End
Object Unseen
  Locomotor = SET_NORMAL Treads
End
Object Broken
  Locomotor = SET_NORMAL Stiff
End
Object Scud
  Locomotor = SET_NORMAL Wobbly
End
Object Spinner
  Locomotor = SET_NORMAL Spinning
End
Object Dart
  Locomotor = SET_NORMAL Thrust
End
Object Jeep
  BuildVariations = JeepOne JeepTwo
End
Object JeepOne
  Geometry = BOX
  GeometryMajorRadius = 8
  GeometryMinorRadius = 4
  Locomotor = SET_NORMAL Wheels
End
Object JeepTwo
  Locomotor = SET_NORMAL Bike
End
Object Boat
  Locomotor = SET_NORMAL Still
  Behavior = FloatUpdate ModuleTag_01
    Enabled = No
  End
End
Object Raft
  Locomotor = SET_NORMAL Still
  Behavior = FloatUpdate ModuleTag_01
    Enabled = Yes
  End
End
Object Buoy
  Behavior = FloatUpdate ModuleTag_01
  End
End
";

/// Treads of springs of their own, wheels of the defaults that bounce on a suspension, a bike's,
/// rotors that tilt and sway by their rudder alone, wheels of a bounce, no speed and a turn angle
/// but no suspension, legs, and the missiles' thrusts.
const LOCOMOTORS: &str = "Locomotor Treads
  Surfaces = GROUND
  Appearance = TREADS
  PitchStiffness = 0.2
  RollStiffness = 0.3
  PitchDamping = 0.8
  RollDamping = 0.7
  UniformAxialDamping = 0.5
  ForwardAccelerationPitchFactor = 2
  LateralAccelerationRollFactor = 4
  AccelerationPitchLimit = 3
  DecelerationPitchLimit = 6
End
Locomotor Wheels
  Surfaces = GROUND
  Appearance = FOUR_WHEELS
  Speed = 60
  BounceAmount = 90
  HasSuspension = Yes
  FrontWheelTurnAngle = 22
  MaximumWheelExtension = -1.5
End
Locomotor Bike
  Surfaces = GROUND
  Appearance = MOTORCYCLE
  Speed = 80
End
Locomotor Rotors
  Surfaces = AIR
  Appearance = HOVER
  ForwardVelocityPitchFactor = -0.125
  LateralVelocityRollFactor = 0.25
  PitchInDirectionOfZVelFactor = 1
  RudderCorrectionDegree = 0.25
  RudderCorrectionRate = 0.03125
  ElevatorCorrectionRate = 0.5
End
Locomotor Still
  Surfaces = GROUND
  Appearance = FOUR_WHEELS
  BounceAmount = 90
  FrontWheelTurnAngle = 22
End
Locomotor Legs
  Surfaces = GROUND
  Appearance = TWO_LEGS
End
Locomotor Stiff
  Surfaces = GROUND
  Appearance = TREADS
  PitchStiffness = 1e40
End
Locomotor Wobbly
  Surfaces = AIR
  Appearance = THRUST
  ThrustRoll = 0.125
  ThrustWobbleRate = 0.25
  ThrustMinWobble = -0.5
  ThrustMaxWobble = 0.75
End
Locomotor Spinning
  Surfaces = AIR
  Appearance = THRUST
  ThrustRoll = -0.0625
  ThrustMinWobble = -0.5
End
Locomotor Thrust
  Surfaces = AIR
  Appearance = THRUST
End
";

#[test]
fn a_tracked_or_wheeled_look_takes_its_locomotors_chassis() {
    let mut files = ObjectFiles::default();
    files.read(OBJECTS.as_bytes()).unwrap();
    let mut rules = ZeroHourRules::of_objects(files.finish());
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    let name = declared;
    let named = [
        "tank", "car", "bike", "heli", "parked", "soldier", "broken", "scud", "spinner", "dart",
        "jeep", "boat", "raft", "buoy",
    ];
    let mut looks: BTreeMap<DeclaredName, ClientUnit> = named
        .map(|look| (name(look), ClientUnit::new(Vec::new())))
        .into();
    let mut losses = LossLog::default();
    ChassisImport::name(&rules, &mut looks, &mut losses).unwrap();
    let num = |value: f32| game_float::to_num(value).unwrap();
    // The tank's springs, each its own, its limits of 3° and 6° in radians.
    assert_eq!(
        looks[&name("tank")].chassis,
        Some(Chassis::Sprung(SprungChassis {
            pitch_stiffness: num(0.2),
            roll_stiffness: num(0.3),
            pitch_damping: num(0.8),
            roll_damping: num(0.7),
            axial_damping: num(0.5),
            forward_pitch: num(2.0),
            lateral_roll: num(4.0),
            accelerating: num(3.0_f32.to_radians()),
            braking: num(6.0_f32.to_radians()),
            ride: ChassisRide::Treads,
            rock: None,
        }))
    );
    // The car's, the template's defaults: stiffness 0.1, damping 0.9, its axes kept whole, and
    // no kick or limit; it rides wheels that bounce 90° a second, π/60 a frame, at 60 m/s, on a
    // suspension that drops them 1.5 m at most and steers them 22°, its body 12 m long and 6 m
    // wide by half.
    let defaults = |ride| {
        Chassis::Sprung(SprungChassis {
            pitch_stiffness: num(0.1),
            roll_stiffness: num(0.1),
            pitch_damping: num(0.9),
            roll_damping: num(0.9),
            axial_damping: Num::ONE,
            forward_pitch: Num::ZERO,
            lateral_roll: Num::ZERO,
            accelerating: Num::ZERO,
            braking: Num::ZERO,
            ride,
            rock: None,
        })
    };
    let wheels = |bounce, length, width| WheelRide {
        bounce,
        suspension: None,
        length: Num::int(length),
        width: Num::int(width),
    };
    let bounce = Bounce {
        kick: num(std::f32::consts::PI / 2.0 / 30.0),
        speed: Num::int(60),
    };
    let suspended = |length, width| {
        ChassisRide::Wheels(WheelRide {
            suspension: Some(Suspension {
                lowest: num(-1.5),
                steer: num(22.0_f32.to_radians()),
            }),
            ..wheels(Some(bounce), length, width)
        })
    };
    let car = suspended(12, 6);
    assert_eq!(looks[&name("car")].chassis, Some(defaults(car)));
    // The jeep's, of no locomotor of its own, is its first chassis's: its wheels, its box 8 m
    // long and 4 m wide by half, not its second's bike.
    let jeep = suspended(8, 4);
    assert_eq!(looks[&name("jeep")].chassis, Some(defaults(jeep)));
    // The bike's two wheels bounce none, its cylinder 5 m by half each way, its minor radius
    // its major; a bounce of no speed bounces none, and a turn angle of no suspension steers none.
    let bike = ChassisRide::Motorcycle(wheels(None, 5, 5));
    assert_eq!(looks[&name("bike")].chassis, Some(defaults(bike)));
    let parked = ChassisRide::Wheels(wheels(None, 1, 1));
    assert_eq!(looks[&name("parked")].chassis, Some(defaults(parked)));
    // The helicopter's, of its first locomotor that has one, past its legs: the air, tilting by
    // its velocity and its climb, swaying by its rudder, and not by an elevator of no angle.
    let air = ChassisRide::Air(AirRide {
        speed_pitch: num(-0.125),
        speed_roll: num(0.25),
        climb_pitch: Num::ONE,
        rudder: Some(Sway {
            angle: num(0.25),
            rate: num(0.03125),
        }),
        elevator: None,
    });
    assert_eq!(looks[&name("heli")].chassis, Some(defaults(air)));
    // A missile's thrust wobbles 0.25 rad a step between −0.5 and 0.75 and spins 0.125 rad a
    // step; one of no wobble rate spins alone, its least wobble unread; and one of neither has
    // no chassis.
    let wobble = Wobble {
        rate: num(0.25),
        least: num(-0.5),
        most: num(0.75),
    };
    let thrust = |wobble, roll| {
        Some(Chassis::Thrust(ThrustChassis {
            wobble,
            roll: num(roll),
        }))
    };
    assert_eq!(looks[&name("scud")].chassis, thrust(Some(wobble), 0.125));
    assert_eq!(looks[&name("spinner")].chassis, thrust(None, -0.0625));
    assert_eq!(looks[&name("dart")].chassis, None);
    // Legs carry no chassis, and an object of no look gains none.
    assert_eq!(looks[&name("soldier")].chassis, None);
    assert!(!looks.contains_key(&name("unseen")));
    // A boat rocks on its parked car's springs, 0.05 rad by the sines of the step times 0.0291
    // and 0.0515; a raft that the float lifts rocks alike, its lift counted; and a buoy of no
    // chassis rocks none, counted.
    let sway = |rate| Sway {
        angle: num(0.05),
        rate: num(rate),
    };
    let rock = Rock {
        pitch: sway(0.0291),
        roll: sway(0.0515),
    };
    let mut rocking = defaults(ChassisRide::Wheels(wheels(None, 1, 1)));
    let Chassis::Sprung(sprung) = &mut rocking else {
        unreachable!("a parked car's chassis is on springs");
    };
    sprung.rock = Some(rock);
    assert_eq!(looks[&name("boat")].chassis, Some(rocking));
    assert_eq!(looks[&name("raft")].chassis, Some(rocking));
    assert_eq!(looks[&name("buoy")].chassis, None);
    // A stiffness of 10⁴⁰ drops the broken tank's chassis alone, counted.
    assert_eq!(looks[&name("broken")].chassis, None);
    let dropped = |name, cause| ImportLoss::Effect(Dropped::of(name, cause));
    assert_eq!(
        losses.finish(),
        [
            dropped("Broken", EffectDropCause::Number),
            dropped("Buoy", EffectDropCause::FloatChassis),
            dropped("Raft", EffectDropCause::FloatLift),
        ]
    );
}
