use std::f32::consts::{FRAC_PI_2, FRAC_PI_8};
use std::num::NonZeroUsize;

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::resource::Resource;
use bevy::math::{Quat, Vec3};
use campfire_client_files::{AirRide, Bounce, Chassis, ChassisRide, Sway, WheelRide};

use crate::view::float_num::FloatNum;
use crate::view::view_dice::ViewDice;

/// The chassis of the drawn units, each pitched and rolled on its springs toward the ground under
/// it, or level in the air, and kicked by its drawing's change of velocity, each step of the
/// effects file, as Zero Hour's `Drawable::calcPhysicsXform` moves a unit's every frame
/// (02-engine-core.md, A chassis follows the ground on springs; 02-engine-core.md, A chassis rides
/// its locomotor's way). Its dice draw a wheel's bounces.
#[derive(Resource, Debug)]
pub(crate) struct ChassisRun {
    sprung: Vec<Sprung>,
    dice: ViewDice,
}

/// On a drawing's root that its chassis tilts: the chassis turns it by its yaw and its tilt, and
/// its glide turns it none.
#[derive(Component, Debug)]
pub(crate) struct Tilts;

/// A type's chassis as the client steps it: the effects file's `Chassis` in floats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ChassisPlay {
    pub(crate) pitch_stiffness: f32,
    pub(crate) roll_stiffness: f32,
    pub(crate) pitch_damping: f32,
    pub(crate) roll_damping: f32,
    pub(crate) axial_damping: f32,
    pub(crate) forward_pitch: f32,
    pub(crate) lateral_roll: f32,
    pub(crate) accelerating: f32,
    pub(crate) braking: f32,
    pub(crate) ride: RidePlay,
}

/// A chassis's `ChassisRide` in floats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum RidePlay {
    Treads,
    Wheels(WheelPlay),
    Motorcycle(WheelPlay),
    Air(AirPlay),
}

/// A `WheelRide` in floats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WheelPlay {
    pub(crate) bounce: Option<BouncePlay>,
    pub(crate) length: f32,
    pub(crate) width: f32,
}

/// A `Bounce` in floats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BouncePlay {
    pub(crate) kick: f32,
    pub(crate) speed: f32,
}

/// An `AirRide` in floats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AirPlay {
    pub(crate) speed_pitch: f32,
    pub(crate) speed_roll: f32,
    pub(crate) climb_pitch: f32,
    pub(crate) rudder: Option<SwayPlay>,
    pub(crate) elevator: Option<SwayPlay>,
}

/// A `Sway` in floats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SwayPlay {
    pub(crate) angle: f32,
    pub(crate) rate: f32,
}

/// A drawing as its chassis follows it: the yaw its unit faces at, in radians, the velocity it
/// moves at, in metres a second, and the normal of the ground under it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ride {
    pub(crate) yaw: f32,
    pub(crate) velocity: Vec3,
    pub(crate) normal: Vec3,
}

/// A pitch or a roll and its rate, in radians and radians a step.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Axis {
    angle: f32,
    rate: f32,
}

/// How a chassis turns and lifts its drawing: a pitch and a roll, in radians, a pitch down and a
/// roll of its left side down positive, as Zero Hour's `PhysicsXformInfo` holds them, a yaw, in
/// radians to its left, and a height in metres.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Pose {
    pub(crate) pitch: f32,
    pub(crate) roll: f32,
    pub(crate) yaw: f32,
    pub(crate) height: f32,
}

/// The phases of a chassis's sways, in radians.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Phases {
    rudder: f32,
    elevator: f32,
}

/// A drawing's chassis: its root, its type's springs, its pitch and its roll toward the ground,
/// the pitch and the roll its change of velocity kicks, the velocity it moved at the step before,
/// the phases of its sways, and its pose at the last two steps.
#[derive(Debug, Clone, PartialEq)]
struct Sprung {
    root: Entity,
    play: ChassisPlay,
    pitch: Axis,
    roll: Axis,
    kick_pitch: Axis,
    kick_roll: Axis,
    velocity: Vec3,
    phases: Phases,
    before: Pose,
    now: Pose,
}

impl ChassisRun {
    /// No chassis, its dice of `seed`.
    pub(crate) const fn new(seed: u64) -> Self {
        Self {
            sprung: Vec::new(),
            dice: ViewDice::new(seed),
        }
    }

    /// Gives the drawing `root`, moving at `velocity`, a chassis of `play`, level.
    pub(crate) fn add(&mut self, root: Entity, play: ChassisPlay, velocity: Vec3) {
        self.sprung.push(Sprung {
            root,
            play,
            pitch: Axis::default(),
            roll: Axis::default(),
            kick_pitch: Axis::default(),
            kick_roll: Axis::default(),
            velocity,
            phases: Phases::default(),
            before: Pose::default(),
            now: Pose::default(),
        });
    }

    /// Steps each chassis a step of `step` seconds, its drawing as `ride` gives it; a drawing
    /// `ride` gives none of went, and its chassis with it.
    pub(crate) fn step(&mut self, step: f32, ride: impl Fn(Entity) -> Option<Ride>) {
        let dice = &mut self.dice;
        self.sprung.retain_mut(|sprung| {
            let Some(ridden) = ride(sprung.root) else {
                return false;
            };
            sprung.step(step, ridden, dice);
            true
        });
    }

    /// Each drawing's root and its chassis's pose, `fraction` of the way from its pose at the
    /// step before the last to its pose at the last, as Zero Hour draws between its frames.
    pub(crate) fn poses(&self, fraction: f32) -> impl Iterator<Item = (Entity, Pose)> + '_ {
        self.sprung.iter().map(move |sprung| {
            let (before, now) = (sprung.before, sprung.now);
            let between = |from: f32, to: f32| from + (to - from) * fraction;
            let pose = Pose {
                pitch: between(before.pitch, now.pitch),
                roll: between(before.roll, now.roll),
                yaw: between(before.yaw, now.yaw),
                height: between(before.height, now.height),
            };
            (sprung.root, pose)
        })
    }
}

impl ChassisPlay {
    /// The client's play of `chassis`.
    pub(crate) fn of(chassis: &Chassis) -> Self {
        let wheels = |ride: &WheelRide| WheelPlay {
            bounce: ride.bounce.map(|bounce: Bounce| BouncePlay {
                kick: bounce.kick.float(),
                speed: bounce.speed.float(),
            }),
            length: ride.length.float(),
            width: ride.width.float(),
        };
        let sway = |sway: Sway| SwayPlay {
            angle: sway.angle.float(),
            rate: sway.rate.float(),
        };
        let air = |ride: &AirRide| AirPlay {
            speed_pitch: ride.speed_pitch.float(),
            speed_roll: ride.speed_roll.float(),
            climb_pitch: ride.climb_pitch.float(),
            rudder: ride.rudder.map(sway),
            elevator: ride.elevator.map(sway),
        };
        Self {
            pitch_stiffness: chassis.pitch_stiffness.float(),
            roll_stiffness: chassis.roll_stiffness.float(),
            pitch_damping: chassis.pitch_damping.float(),
            roll_damping: chassis.roll_damping.float(),
            axial_damping: chassis.axial_damping.float(),
            forward_pitch: chassis.forward_pitch.float(),
            lateral_roll: chassis.lateral_roll.float(),
            accelerating: chassis.accelerating.float(),
            braking: chassis.braking.float(),
            ride: match &chassis.ride {
                ChassisRide::Treads => RidePlay::Treads,
                ChassisRide::Wheels(ride) => RidePlay::Wheels(wheels(ride)),
                ChassisRide::Motorcycle(ride) => RidePlay::Motorcycle(wheels(ride)),
                ChassisRide::Air(ride) => RidePlay::Air(air(ride)),
            },
        }
    }
}

impl Pose {
    /// Its turn of a drawing whose model faces `x`, up `y`: pitched about its right, `z`, rolled
    /// about its facing, then yawed about its up, as Zero Hour turns its matrix about its left,
    /// its facing and its up.
    pub(crate) fn turn(self) -> Quat {
        Quat::from_rotation_z(-self.pitch)
            * Quat::from_rotation_x(-self.roll)
            * Quat::from_rotation_y(self.yaw)
    }
}

impl Axis {
    /// Moves it by a spring of `stiffness` toward `rest` and a damper of `damping`, a step.
    fn spring(&mut self, rest: f32, stiffness: f32, damping: f32) {
        self.rate += -stiffness * (self.angle - rest) - damping * self.rate;
    }
}

impl WheelPlay {
    /// The height its body stands at as `pose` tilts it off `ground`: its half length times the
    /// sine of the pitch off it and its half width times that of the roll, each over 4, or less
    /// past π/8 of pitch, as `calcPhysicsXformWheels` lifts it.
    fn height(self, pose: Pose, ground: Pose) -> f32 {
        let pitch = pose.pitch - ground.pitch;
        let lift = (self.length * pitch.sin()).abs()
            + (self.width * (pose.roll - ground.roll).sin()).abs();
        let off = pitch.abs();
        let divisor = if off > FRAC_PI_8 {
            (4.0 * FRAC_PI_8 + (off - FRAC_PI_8)) / off
        } else {
            4.0
        };
        lift / divisor
    }
}

impl Sprung {
    /// Kicks its pitch's and its roll's rates by `bounce` at `speed` metres a second, as a
    /// wheel's bounce does: above a tenth of its speed, whose share scales it, while both rates are
    /// below a quarter and an eighth of its scaled kick, by the kick up or down on the pitch and
    /// half of it either way on the roll, one of the four drawn, as `calcPhysicsXformWheels`
    /// bounces.
    fn bounce(&mut self, bounce: BouncePlay, speed: f32, dice: &mut ViewDice) {
        if speed <= bounce.speed / 10.0 {
            return;
        }
        let kick = bounce.kick * speed / bounce.speed;
        if self.pitch.rate.abs() >= kick / 4.0 || self.roll.rate.abs() >= kick / 8.0 {
            return;
        }
        let corner = dice.below(NonZeroUsize::new(4).expect("four corners"));
        self.pitch.rate += if corner.is_multiple_of(2) {
            -kick
        } else {
            kick
        };
        self.roll.rate += if corner < 2 { -kick / 2.0 } else { kick / 2.0 };
    }

    /// Steps it `step` seconds, its drawing as `ride` gives it, as its ride's
    /// `calcPhysicsXform` does a frame: a wheel's bounce; its pitch and its roll by their springs
    /// toward the ground's slope along and across its facing, times π/2, or level in the air, a
    /// pitch's rate down halved on treads and four wheels; both scaled by its axes' damping; its
    /// kicks back toward none; then its pose, the two together, a motorcycle's never rolled; then
    /// in the air its velocity along and across its facing and the angle it climbs at, each a
    /// step's, added to its pitch and its roll; a kick of its change of velocity along and across
    /// its facing this step, and its kicks held within its limits; and last a wheel's height, or
    /// the air's sways.
    fn step(&mut self, step: f32, ride: Ride, dice: &mut ViewDice) {
        // The least climb in metres a step the air's pitch follows, as `TINY_DZ` is a frame's.
        const STILL_CLIMB: f32 = 0.001;
        let play = self.play;
        let (sin, cos) = ride.yaw.sin_cos();
        let facing = Vec3::new(cos, 0.0, -sin);
        let left = Vec3::new(-sin, 0.0, -cos);
        let ground = match play.ride {
            RidePlay::Air(_) => Pose::default(),
            RidePlay::Treads | RidePlay::Wheels(_) | RidePlay::Motorcycle(_) => Pose {
                pitch: ride.normal.dot(facing) * FRAC_PI_2,
                roll: ride.normal.dot(left) * FRAC_PI_2,
                ..Pose::default()
            },
        };
        if let RidePlay::Wheels(wheels) | RidePlay::Motorcycle(wheels) = play.ride
            && let Some(bounce) = wheels.bounce
        {
            self.bounce(bounce, ride.velocity.length(), dice);
        }
        self.pitch
            .spring(ground.pitch, play.pitch_stiffness, play.pitch_damping);
        if matches!(play.ride, RidePlay::Treads | RidePlay::Wheels(_)) && self.pitch.rate > 0.0 {
            self.pitch.rate *= 0.5;
        }
        self.roll
            .spring(ground.roll, play.roll_stiffness, play.roll_damping);
        self.pitch.angle += self.pitch.rate * play.axial_damping;
        self.roll.angle += self.roll.rate * play.axial_damping;
        self.kick_pitch
            .spring(0.0, play.pitch_stiffness, play.pitch_damping);
        self.kick_pitch.angle += self.kick_pitch.rate;
        self.kick_roll
            .spring(0.0, play.roll_stiffness, play.roll_damping);
        self.kick_roll.angle += self.kick_roll.rate;
        let mut now = Pose {
            pitch: self.pitch.angle + self.kick_pitch.angle,
            roll: self.roll.angle + self.kick_roll.angle,
            ..Pose::default()
        };
        if let RidePlay::Motorcycle(_) = play.ride {
            // As `calcPhysicsXformMotorcycle` keeps a roll only above 0.5 and below −0.5, none.
            now.roll = 0.0;
        }
        // A step's move and its change of velocity, in metres a step and a step squared.
        let moved = ride.velocity * step;
        let change = (ride.velocity - self.velocity) * step;
        self.velocity = ride.velocity;
        if let RidePlay::Air(air) = play.ride {
            if moved.y.abs() > STILL_CLIMB {
                let flat = Vec3::new(moved.x, 0.0, moved.z).length();
                self.pitch.angle -= air.climb_pitch * moved.y.atan2(flat);
            }
            self.pitch.angle -= air.speed_pitch * moved.dot(facing);
            self.roll.angle -= air.speed_roll * moved.dot(left);
        }
        self.kick_pitch.rate -= play.forward_pitch * change.dot(facing);
        self.kick_roll.rate -= play.lateral_roll * change.dot(left);
        // Down past its braking's limit, else up past its accelerating's, as Zero Hour tests them.
        let hold = |angle: f32| {
            if angle > play.braking {
                play.braking
            } else if angle < -play.accelerating {
                -play.accelerating
            } else {
                angle
            }
        };
        self.kick_pitch.angle = hold(self.kick_pitch.angle);
        self.kick_roll.angle = hold(self.kick_roll.angle);
        match play.ride {
            RidePlay::Treads => {}
            RidePlay::Wheels(wheels) | RidePlay::Motorcycle(wheels) => {
                now.height = wheels.height(now, ground);
            }
            RidePlay::Air(air) => {
                if let Some(rudder) = air.rudder {
                    self.phases.rudder += rudder.rate;
                    now.yaw = rudder.angle * self.phases.rudder.sin();
                }
                if let Some(elevator) = air.elevator {
                    self.phases.elevator += elevator.rate;
                    now.pitch += elevator.angle * self.phases.elevator.cos();
                }
            }
        }
        self.before = self.now;
        self.now = now;
    }
}

#[cfg(test)]
mod tests;
