use campfire_math::Num;
use serde::{Deserialize, Serialize};

/// How a unit's drawing pitches, rolls and turns by its locomotor's appearance, as Zero Hour's
/// `Drawable::calcPhysicsXform` moves it, each step of the effects file: on springs, as a tank's,
/// a car's or a flier's, or by its thrust, as a missile's (02-engine-core.md, A chassis rides its
/// locomotor's way).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Chassis {
    Sprung(SprungChassis),
    Thrust(ThrustChassis),
}

/// A chassis on springs (02-engine-core.md, A chassis follows the ground on springs): the
/// stiffness and the damping of its pitch's and its roll's springs, each a share a step, the
/// share of each step's change its axes keep, the pitch and the roll a step's change of velocity
/// along and across its facing, in metres a step, kicks it by, the most it pitches up as it
/// accelerates and down as it brakes, in radians, what it rides on, and its rock as it floats,
/// none of a drawing that does not float.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SprungChassis {
    pub pitch_stiffness: Num,
    pub roll_stiffness: Num,
    pub pitch_damping: Num,
    pub roll_damping: Num,
    pub axial_damping: Num,
    pub forward_pitch: Num,
    pub lateral_roll: Num,
    pub accelerating: Num,
    pub braking: Num,
    pub ride: ChassisRide,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rock: Option<Rock>,
}

/// A floating drawing's rock (02-engine-core.md, A floating drawing rocks with the match's
/// steps): its pitch's and its roll's sways, each along a sine of the effects' steps since the
/// match's start, so every floating drawing rocks with every other, turned before its springs'
/// pose, as Zero Hour's `FloatUpdate` sets its drawing's instance matrix each frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rock {
    pub pitch: Sway,
    pub roll: Sway,
}

/// A thrust's chassis, as `calcPhysicsXformThrust` moves a missile's drawing: its wobble, none
/// of a thrust that does not wobble, and the radians it rolls a step, its spin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThrustChassis {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wobble: Option<Wobble>,
    pub roll: Num,
}

/// A wobble: its pitch and its yaw swing together by `rate` radians a step between `least` and
/// `most`, by half of it within two steps of either end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wobble {
    pub rate: Num,
    pub least: Num,
    pub most: Num,
}

/// What a chassis rides on: treads, which follow the ground; four wheels, which follow it, bounce
/// and lift the body as it tilts off it; a motorcycle's two, which do the same but never roll; or
/// the air, where it levels and tilts by its velocity (02-engine-core.md, A chassis rides its
/// locomotor's way).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChassisRide {
    Treads,
    Wheels(WheelRide),
    Motorcycle(WheelRide),
    Air(AirRide),
}

/// A wheeled chassis's ride: its bounce, none of a type that does not bounce, its suspension,
/// none of a type whose wheels neither steer nor lower, and its body's half length and half width
/// in metres, which lift it as it tilts off the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WheelRide {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounce: Option<Bounce>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suspension: Option<Suspension>,
    pub length: Num,
    pub width: Num,
}

/// A wheel's suspension (02-engine-core.md, A suspension steers and lowers its wheels): the
/// lowest offset its wheels drop to, in metres up, and the radians its front wheels steer while
/// its unit turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suspension {
    pub lowest: Num,
    pub steer: Num,
}

/// A wheel's random bounce: the most radians a step its pitch's rate takes, at its `speed`, its
/// locomotor's in metres a second, of which a share of its own scales it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bounce {
    pub kick: Num,
    pub speed: Num,
}

/// A chassis in the air: the pitch and the roll its velocity along and across its facing, in
/// metres a step, adds each step, and the share of the angle it climbs at that pitches it up; and
/// the sways of its yaw and its pitch, none of a type that does not sway.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirRide {
    pub speed_pitch: Num,
    pub speed_roll: Num,
    pub climb_pitch: Num,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rudder: Option<Sway>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elevator: Option<Sway>,
}

/// A sway: the most radians it turns, along a sine whose phase moves `rate` radians a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sway {
    pub angle: Num,
    pub rate: Num,
}
