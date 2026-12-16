use campfire_math::Num;

use super::*;
use crate::zero_hour::format::ini::object_ini::ObjectFiles;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::samples::declared;

/// A tank, a boxed car, a round bike, a helicopter, a still car and a soldier, each of its own
/// normal locomotor, the helicopter's after a soldier's, a tank of no look, and a tank whose pitch
/// stiffness no `Num` holds.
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
";

/// Treads of springs of their own, wheels of the defaults that bounce, a bike's, rotors that tilt
/// and sway by their rudder alone, wheels of a bounce and no speed, and legs.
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
";

#[test]
fn a_tracked_or_wheeled_look_takes_its_locomotors_chassis() {
    let mut files = ObjectFiles::default();
    files.read(OBJECTS.as_bytes()).unwrap();
    let objects = files.finish();
    let mut locomotors = LocomotorIni::default();
    locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    let name = declared;
    let named = ["tank", "car", "bike", "heli", "parked", "soldier", "broken"];
    let mut looks: BTreeMap<DeclaredName, ClientUnit> = named
        .map(|look| (name(look), ClientUnit::new(Vec::new())))
        .into();
    let mut losses = LossLog::default();
    ChassisImport::name(&objects, &locomotors, &mut looks, &mut losses).unwrap();
    let num = |value: f32| game_float::to_num(value).unwrap();
    // The tank's springs, each its own, its limits of 3° and 6° in radians.
    assert_eq!(
        looks[&name("tank")].chassis,
        Some(Chassis {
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
        })
    );
    // The car's, the template's defaults: stiffness 0.1, damping 0.9, its axes kept whole, and
    // no kick or limit; it rides wheels that bounce 90° a second, π/60 a frame, at 60 m/s, its
    // body 12 m long and 6 m wide by half.
    let defaults = |ride| Chassis {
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
    };
    let wheels = |bounce, length, width| WheelRide {
        bounce,
        length: Num::int(length),
        width: Num::int(width),
    };
    let bounce = Bounce {
        kick: num(std::f32::consts::PI / 2.0 / 30.0),
        speed: Num::int(60),
    };
    let car = ChassisRide::Wheels(wheels(Some(bounce), 12, 6));
    assert_eq!(looks[&name("car")].chassis, Some(defaults(car)));
    // The bike's two wheels bounce none, its cylinder 5 m by half each way, its minor radius
    // its major; a bounce of no speed bounces none.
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
    // Legs carry no chassis, and an object of no look gains none.
    assert_eq!(looks[&name("soldier")].chassis, None);
    assert!(!looks.contains_key(&name("unseen")));
    // A stiffness of 10⁴⁰ drops the broken tank's chassis alone, counted.
    assert_eq!(looks[&name("broken")].chassis, None);
    let broken = Dropped::of("Broken", EffectDropCause::Number);
    assert_eq!(losses.finish(), [ImportLoss::Effect(broken)]);
}
