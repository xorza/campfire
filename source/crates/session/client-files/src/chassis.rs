use campfire_math::Num;
use serde::{Deserialize, Serialize};

/// A unit's chassis, which its drawing pitches and rolls on springs, as Zero Hour's
/// `Drawable::calcPhysicsXform` moves it, each step of the effects file (02-engine-core.md, A
/// chassis follows the ground on springs): the stiffness and the damping of its pitch's and its
/// roll's springs, each a share a step, the share of each step's change its axes keep, the pitch
/// and the roll a step's change of velocity along and across its facing, in metres a step, kicks
/// it by, the most it pitches up as it accelerates and down as it brakes, in radians, and what it
/// rides on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chassis {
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

/// A wheeled chassis's ride: its bounce, none of a type that does not bounce, and its body's
/// half length and half width in metres, which lift it as it tilts off the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WheelRide {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounce: Option<Bounce>,
    pub length: Num,
    pub width: Num,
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
