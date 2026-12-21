use std::f32::consts::{FRAC_PI_2, FRAC_PI_8, PI, TAU};
use std::num::NonZeroUsize;

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::resource::Resource;
use bevy::math::{Quat, Vec3};
use campfire_client_files::{
    AirRide, Axle, Bounce, Chassis, ChassisRide, RidePhysics, Rock, SprungChassis, Suspension,
    Sway, ThrustChassis, WheelRide, WheelSide, Wobble,
};
use campfire_navigation::Turning;

use crate::view::effects::chassis_run::overlap::{Lift, Overlap};
use crate::view::float_num::FloatNum;
use crate::view::view_dice::ViewDice;
use crate::view::wheel_pose::WheelPose;

pub(crate) mod overlap;

/// The chassis of the drawn units, each pitched and rolled on its springs toward the ground under
/// it, or level in the air, and kicked by its drawing's change of velocity, or wobbled and spun
/// by its thrust, each step of the effects file, as Zero Hour's `Drawable::calcPhysicsXform`
/// moves a unit's every frame, and the wheels of each on springs steered, lowered and rolled
/// (12-client.md, A chassis follows the ground on springs; 12-client.md, A chassis
/// rides its locomotor's way; 12-client.md, A suspension steers and lowers its wheels),
/// and those that float rocked by the steps it ran since the match's start (12-client.md, A
/// floating drawing rocks with the match's steps), all by the effects file's ride. Its dice draw
/// a wheel's bounces.
#[derive(Resource, Debug)]
pub(crate) struct ChassisRun {
    rides: RidePhysics,
    sprung: Vec<Sprung>,
    thrusts: Vec<Thrusting>,
    dice: ViewDice,
    steps: u64,
}

/// On a drawing's root that its chassis tilts: the turn its chassis gives it after its heading,
/// its rock and then its springs', and its lift in metres over the place its glide gives it, which
/// its glide composes into its transform.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct ChassisPose {
    pub(crate) turn: Quat,
    pub(crate) height: f32,
}

/// A type's chassis as the client steps it: the effects file's `Chassis` in floats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ChassisPlay {
    Sprung(SprungPlay),
    Thrust(ThrustPlay),
}

/// A `SprungChassis` in floats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SprungPlay {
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
    pub(crate) rock: Option<RockPlay>,
}

/// A `Rock` in floats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RockPlay {
    pub(crate) pitch: SwayPlay,
    pub(crate) roll: SwayPlay,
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
    pub(crate) suspension: Option<SuspensionPlay>,
    pub(crate) length: f32,
    pub(crate) width: f32,
}

/// A `Suspension` in floats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SuspensionPlay {
    pub(crate) lowest: f32,
    pub(crate) steer: f32,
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

/// A `ThrustChassis` in floats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ThrustPlay {
    pub(crate) wobble: Option<WobblePlay>,
    pub(crate) roll: f32,
}

/// A `Wobble` in floats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WobblePlay {
    pub(crate) rate: f32,
    pub(crate) least: f32,
    pub(crate) most: f32,
}

/// A drawing as its chassis follows it: the yaw its unit faces at, in radians, the velocity it
/// moves at, in metres a second, the normal of the ground under it, the way its unit turned its
/// last tick, straight for a drawing of no unit that turns, and the unit it drives over, of a
/// body and a look that is ridden, none else.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ride {
    pub(crate) yaw: f32,
    pub(crate) velocity: Vec3,
    pub(crate) normal: Vec3,
    pub(crate) turning: Turning,
    pub(crate) over: Option<Overlap>,
}

/// A drawing's chassis as drawn: its root, its pose, of a chassis on springs its wheels, and its
/// rock, which turns it before its pose, none of a drawing that does not float.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ChassisDrawn {
    pub(crate) root: Entity,
    pub(crate) pose: Pose,
    pub(crate) wheels: Option<WheelPose>,
    pub(crate) rock: Quat,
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
/// the phases of its sways, its pose at the last two steps, its wheels, and its lift over what it
/// rides.
#[derive(Debug, Clone, PartialEq)]
struct Sprung {
    root: Entity,
    play: SprungPlay,
    pitch: Axis,
    roll: Axis,
    kick_pitch: Axis,
    kick_roll: Axis,
    velocity: Vec3,
    phases: Phases,
    before: Pose,
    now: Pose,
    wheels: Wheels,
    lift: Lift,
}

/// A chassis's wheels: their pose at the last two steps, and the way its unit turned the step
/// before, by which its rear wheels slide this step, as `W3DTruckDraw` reads its powerslide a
/// frame late.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Wheels {
    before: WheelPose,
    now: WheelPose,
    turned: Turning,
}

/// Which way a wobble swings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Swing {
    Up,
    Down,
}

/// A drawing's thrust: its root, its type's thrust, the angle its pitch and its yaw wobble at
/// and the way it swings, and its pose at the last two steps.
#[derive(Debug, Clone, PartialEq)]
struct Thrusting {
    root: Entity,
    play: ThrustPlay,
    wobble: f32,
    swing: Swing,
    before: Pose,
    now: Pose,
}

impl ChassisRun {
    /// No chassis, each to ride by `rides`, its dice of `seed`.
    pub(crate) const fn new(rides: RidePhysics, seed: u64) -> Self {
        Self {
            rides,
            sprung: Vec::new(),
            thrusts: Vec::new(),
            dice: ViewDice::new(seed),
            steps: 0,
        }
    }

    /// Gives the drawing `root`, moving at `velocity`, a chassis of `play`, level, a wobble
    /// swinging up first, as `DrawableLocoInfo` starts.
    pub(crate) fn add(&mut self, root: Entity, play: ChassisPlay, velocity: Vec3) {
        match play {
            ChassisPlay::Sprung(play) => self.sprung.push(Sprung {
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
                wheels: Wheels::default(),
                lift: Lift::default(),
            }),
            ChassisPlay::Thrust(play) => self.thrusts.push(Thrusting {
                root,
                play,
                wobble: 0.0,
                swing: Swing::Up,
                before: Pose::default(),
                now: Pose::default(),
            }),
        }
    }

    /// Steps each chassis a step of `step` seconds, its drawing as `ride` gives it; a drawing
    /// `ride` gives none of went, and its chassis with it.
    pub(crate) fn step(&mut self, step: f32, ride: impl Fn(Entity) -> Option<Ride>) {
        self.steps += 1;
        let (rides, dice) = (self.rides, &mut self.dice);
        self.sprung.retain_mut(|sprung| {
            let Some(ridden) = ride(sprung.root) else {
                return false;
            };
            sprung.step(step, rides, ridden, dice);
            true
        });
        self.thrusts.retain_mut(|thrusting| {
            if ride(thrusting.root).is_none() {
                return false;
            }
            thrusting.step();
            true
        });
    }

    /// Each drawing's chassis, `fraction` of the way from its pose and its wheels at the step
    /// before the last to those at the last, as Zero Hour draws between its frames, and of one
    /// that floats its rock there.
    pub(crate) fn poses(&self, fraction: f32) -> impl Iterator<Item = ChassisDrawn> + '_ {
        // The steps run before the last, and the share of the last, in a whole turn's phase,
        // which an f64 holds to a match's end and a sway's rate makes no wider than an f32's.
        let at = self.steps.saturating_sub(1) as f64 + f64::from(fraction);
        let sprung = self.sprung.iter().map(move |sprung| ChassisDrawn {
            root: sprung.root,
            pose: Pose::between(sprung.before, sprung.now, fraction),
            rock: sprung
                .play
                .rock
                .map_or(Quat::IDENTITY, |rock| rock.turn(at)),
            wheels: Some(WheelPose::between(
                sprung.wheels.before,
                sprung.wheels.now,
                fraction,
            )),
        });
        let thrusts = self.thrusts.iter().map(move |thrust| ChassisDrawn {
            root: thrust.root,
            pose: Pose::between(thrust.before, thrust.now, fraction),
            rock: Quat::IDENTITY,
            wheels: None,
        });
        sprung.chain(thrusts)
    }
}

impl ChassisPlay {
    /// The client's play of `chassis`.
    pub(crate) fn of(chassis: &Chassis) -> Self {
        match chassis {
            Chassis::Sprung(sprung) => Self::Sprung(SprungPlay::of(sprung)),
            Chassis::Thrust(thrust) => Self::Thrust(ThrustPlay::of(thrust)),
        }
    }
}

impl ThrustPlay {
    /// The client's play of `thrust`.
    fn of(thrust: &ThrustChassis) -> Self {
        Self {
            wobble: thrust.wobble.map(|wobble: Wobble| WobblePlay {
                rate: wobble.rate.float(),
                least: wobble.least.float(),
                most: wobble.most.float(),
            }),
            roll: thrust.roll.float(),
        }
    }
}

impl SprungPlay {
    /// The client's play of `chassis`.
    fn of(chassis: &SprungChassis) -> Self {
        let wheels = |ride: &WheelRide| WheelPlay {
            bounce: ride.bounce.map(|bounce: Bounce| BouncePlay {
                kick: bounce.kick.float(),
                speed: bounce.speed.float(),
            }),
            suspension: ride
                .suspension
                .map(|suspension: Suspension| SuspensionPlay {
                    lowest: suspension.lowest.float(),
                    steer: suspension.steer.float(),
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
            rock: chassis.rock.map(|rock: Rock| RockPlay {
                pitch: sway(rock.pitch),
                roll: sway(rock.roll),
            }),
        }
    }
}

impl RockPlay {
    /// Its turn `steps` steps since the match's start: its pitch and its roll each its angle by
    /// the sine of its phase there, turned as a chassis's pose turns.
    fn turn(self, steps: f64) -> Quat {
        let angle = |sway: SwayPlay| {
            let phase = (steps * f64::from(sway.rate)).rem_euclid(std::f64::consts::TAU);
            sway.angle * (phase as f32).sin()
        };
        let pose = Pose {
            pitch: angle(self.pitch),
            roll: angle(self.roll),
            ..Pose::default()
        };
        pose.turn()
    }
}

impl Pose {
    /// It `fraction` of the way from `before` to `now`.
    fn between(before: Self, now: Self, fraction: f32) -> Self {
        let between = |from: f32, to: f32| from + (to - from) * fraction;
        Self {
            pitch: between(before.pitch, now.pitch),
            roll: between(before.roll, now.roll),
            yaw: between(before.yaw, now.yaw),
            height: between(before.height, now.height),
        }
    }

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
    /// `calcPhysicsXform` does a frame: on treads, the unit it drives over ridden, its normal in
    /// place of the ground's, or its pitch kicked as it leaves one it was lifted over; a wheel's
    /// bounce; its pitch and its roll by their springs toward the ground's slope along and across
    /// its facing, times π/2, or level in the air, while it touches the ground or overlaps a unit,
    /// a pitch's rate down halved on treads and four wheels; both scaled by its axes' damping; its
    /// kicks back toward none; then its pose, the two together, a motorcycle's never rolled; then
    /// in the air its velocity along and across its facing and the angle it climbs at, each a
    /// step's, added to its pitch and its roll; a kick of its change of velocity along and across
    /// its facing this step, and its kicks held within its limits; then a wheel's height, a
    /// tread's lift, or the air's sways; and last its wheels, by its pose off the ground.
    fn step(&mut self, step: f32, rides: RidePhysics, ride: Ride, dice: &mut ViewDice) {
        let play = self.play;
        let (sin, cos) = ride.yaw.sin_cos();
        let facing = Vec3::new(cos, 0.0, -sin);
        let left = Vec3::new(-sin, 0.0, -cos);
        // A step's move and its change of velocity, in metres a step and a step squared.
        let moved = ride.velocity * step;
        let change = (ride.velocity - self.velocity) * step;
        // On treads, the unit it drives over, as `calcPhysicsXformTreads` alone rides one.
        let over = ride.over.filter(|_| matches!(play.ride, RidePlay::Treads));
        let mut normal = ride.normal;
        let mut lift = 0.0;
        match over {
            Some(over) => {
                let flat = Vec3::new(moved.x, 0.0, moved.z).length();
                if let Some(ridden) = over.ride(rides, flat, dice) {
                    normal = ridden.normal;
                    lift = ridden.lift;
                }
            }
            None if self.lift.overlapped && self.lift.height > 0.0 => {
                self.pitch.rate += rides.leave_kick;
            }
            None => {}
        }
        self.lift.overlapped = over.is_some();
        let ground = match play.ride {
            RidePlay::Air(_) => Pose::default(),
            RidePlay::Treads | RidePlay::Wheels(_) | RidePlay::Motorcycle(_) => Pose {
                pitch: normal.dot(facing) * FRAC_PI_2,
                roll: normal.dot(left) * FRAC_PI_2,
                ..Pose::default()
            },
        };
        if let RidePlay::Wheels(wheels) | RidePlay::Motorcycle(wheels) = play.ride
            && let Some(bounce) = wheels.bounce
        {
            self.bounce(bounce, ride.velocity.length(), dice);
        }
        // The ground pushes back only while it touches it, or a unit it overlaps does.
        if over.is_some() || self.lift.height <= 0.0 {
            self.pitch
                .spring(ground.pitch, play.pitch_stiffness, play.pitch_damping);
            if matches!(play.ride, RidePlay::Treads | RidePlay::Wheels(_)) && self.pitch.rate > 0.0
            {
                self.pitch.rate *= 0.5;
            }
            self.roll
                .spring(ground.roll, play.roll_stiffness, play.roll_damping);
        }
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
        self.velocity = ride.velocity;
        if let RidePlay::Air(air) = play.ride {
            if moved.y.abs() > rides.still_climb {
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
            RidePlay::Treads => now.height = self.lift.rise(lift, rides.lift_fall),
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
        let off = Pose {
            pitch: now.pitch - ground.pitch,
            roll: now.roll - ground.roll,
            ..Pose::default()
        };
        self.roll(rides, ride, moved.length(), off);
        self.before = self.now;
        self.now = now;
    }

    /// Rolls its wheels `moved` metres, its drawing as `ride` gives it, its pose `off` the
    /// ground, as `W3DTruckDraw` spins its tires and `calcPhysicsXformWheels` and
    /// `calcPhysicsXformMotorcycle` fill their `TWheelInfo` a frame: backward while its velocity
    /// points behind its facing, its rear sliding a step more, either way, while its unit turned
    /// the step before; and on a suspension, its front steered the ride's share of the way toward
    /// its steer the way its unit turns, the other way backing, and each wheel's offset toward its
    /// share of the pitch and the roll off the ground over its half length and width, lowered by
    /// the ride's spring, at once up and halfway down, never below its lowest, a motorcycle's of
    /// its pitch alone
    /// (12-client.md, A tire spins the way its drawing moves; 12-client.md, A
    /// suspension steers and lowers its wheels).
    fn roll(&mut self, rides: RidePhysics, ride: Ride, moved: f32, off: Pose) {
        let spring = rides.wheel_spring;
        let (sin, cos) = ride.yaw.sin_cos();
        let backs = ride.velocity.dot(Vec3::new(cos, 0.0, -sin)) < 0.0;
        let way = if backs { -1.0 } else { 1.0 };
        let wheels = &mut self.wheels;
        let mut now = wheels.now;
        now.rolled += f64::from(way * moved);
        if wheels.turned != Turning::Straight {
            now.slid += f64::from(way);
        }
        wheels.turned = ride.turning;
        let suspended = match self.play.ride {
            RidePlay::Wheels(play) | RidePlay::Motorcycle(play) => {
                play.suspension.map(|suspension| (play, suspension))
            }
            RidePlay::Treads | RidePlay::Air(_) => None,
        };
        if let Some((play, suspension)) = suspended {
            let steer = match ride.turning {
                Turning::Left => suspension.steer,
                Turning::Right => -suspension.steer,
                Turning::Straight => 0.0,
            };
            now.steer += (steer * way - now.steer) * rides.wheel_steer;
            let pitch = play.length * off.pitch.sin();
            let roll = play.width * off.roll.sin();
            let [front, rear] = if pitch < 0.0 {
                [
                    spring * (pitch / 3.0 + pitch / 2.0),
                    -pitch / 2.0 + pitch / 4.0,
                ]
            } else {
                [
                    -pitch / 4.0 + pitch / 2.0,
                    spring * (-pitch / 2.0 + -pitch / 3.0),
                ]
            };
            let [left, right] = if let RidePlay::Motorcycle(_) = self.play.ride {
                [0.0, 0.0]
            } else if roll > 0.0 {
                [roll / 2.0 - roll / 4.0, -spring * (roll / 3.0 + roll / 2.0)]
            } else {
                [spring * (roll / 3.0 + roll / 2.0), -roll / 2.0 + roll / 4.0]
            };
            for axle in [Axle::Front, Axle::Rear] {
                for side in [WheelSide::Left, WheelSide::Right] {
                    let target = match axle {
                        Axle::Front => front,
                        Axle::Rear => rear,
                    } + match side {
                        WheelSide::Left => left,
                        WheelSide::Right => right,
                    };
                    let height = &mut now.heights[WheelPose::wheel(axle, side)];
                    *height = if target < *height {
                        *height + (target - *height) / 2.0
                    } else {
                        target
                    };
                    *height = height.max(suspension.lowest);
                }
            }
        }
        wheels.before = wheels.now;
        wheels.now = now;
    }
}

impl Thrusting {
    /// Steps it a step, as `calcPhysicsXformThrust` does a frame: its wobble by its rate toward
    /// the end it swings to, by half of it within two rates of that end, turning back once at or
    /// past it, its pitch and its yaw at it; and its roll by its spin, kept within a half turn
    /// either way, its pose before turned with it, so a drawing between the two turns the short
    /// way.
    fn step(&mut self) {
        if let Some(wobble) = self.play.wobble {
            match self.swing {
                Swing::Up => {
                    self.wobble += if self.wobble < wobble.most - wobble.rate * 2.0 {
                        wobble.rate
                    } else {
                        wobble.rate / 2.0
                    };
                    if self.wobble >= wobble.most {
                        self.swing = Swing::Down;
                    }
                }
                Swing::Down => {
                    self.wobble -= if self.wobble >= wobble.least + wobble.rate * 2.0 {
                        wobble.rate
                    } else {
                        wobble.rate / 2.0
                    };
                    if self.wobble <= wobble.least {
                        self.swing = Swing::Up;
                    }
                }
            }
        }
        self.before = self.now;
        let mut roll = self.now.roll + self.play.roll;
        if roll.abs() > PI {
            let turn = TAU.copysign(roll);
            roll -= turn;
            self.before.roll -= turn;
        }
        self.now = Pose {
            pitch: self.wobble,
            roll,
            yaw: self.wobble,
            height: 0.0,
        };
    }
}

#[cfg(test)]
mod tests;
