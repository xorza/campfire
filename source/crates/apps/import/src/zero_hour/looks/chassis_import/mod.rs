use std::collections::BTreeMap;

use campfire_client_files::{
    AirRide, Bounce, Chassis, ChassisRide, ClientUnit, Rock, SprungChassis, Suspension, Sway,
    ThrustChassis, WheelRide, Wobble,
};
use campfire_common::DeclaredName;

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::error::FloatError;
use crate::zero_hour::format::ini::locomotor_ini::{Appearance, IniSway, IniThrust, Locomotor};
use crate::zero_hour::format::ini::object_ini::geometry::Geometry;
use crate::zero_hour::format::{game_float, game_frames};
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::effect_drop_cause::EffectDropCause;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;

/// The chassis of the install's tracked, wheeled, hovering and winged units and its missiles that
/// wobble or spin (02-engine-core.md, A chassis follows the ground on springs; 02-engine-core.md,
/// A chassis rides its locomotor's way).
#[derive(Debug)]
pub(crate) struct ChassisImport;

impl ChassisImport {
    /// Names in `looks` the chassis of each object of `rules` whose first normal locomotor that
    /// moves its drawing has one, as `Drawable::calcPhysicsXform` moves the drawing of its
    /// current locomotor, a parent of build variations its first variation's, whose locomotor its
    /// type moves by (09-zero-hour.md, A variation varies the body and the look alone); one of a
    /// number the engine cannot hold goes, written to `losses`; and the rock of each that floats,
    /// of its chassis on springs, a float that lifts its object or of no such chassis written to
    /// `losses` (02-engine-core.md, A floating drawing rocks with the match's steps).
    pub(crate) fn name(
        rules: &ZeroHourRules,
        looks: &mut BTreeMap<DeclaredName, ClientUnit>,
        losses: &mut LossLog,
    ) -> Result<(), ZeroHourError> {
        for object in rules.objects.objects() {
            let Some(look) = looks.get_mut(TypeName::of(object)?.declared()) else {
                continue;
            };
            let fielded = rules.variations.fielded(&rules.objects, object);
            let posed = fielded
                .locomotors()
                .iter()
                .filter_map(|name| rules.locomotors.get(name))
                .find(|locomotor| locomotor.poses());
            if let Some(locomotor) = posed {
                match Self::of(locomotor, fielded.geometry()) {
                    Ok(chassis) => look.chassis = chassis,
                    Err(_) => losses.drop(Dropped::of(&object.name, EffectDropCause::Number)),
                }
            }
            let Some(float) = object.float() else {
                continue;
            };
            if float.lifts {
                losses.drop(Dropped::of(&object.name, EffectDropCause::FloatLift));
            }
            match &mut look.chassis {
                Some(Chassis::Sprung(sprung)) => sprung.rock = Some(Self::rock()),
                Some(Chassis::Thrust(_)) | None => {
                    losses.drop(Dropped::of(&object.name, EffectDropCause::FloatChassis));
                }
            }
        }
        Ok(())
    }

    /// A float's rock, as `FloatUpdate::update` turns its drawing each frame, the effects' step:
    /// 0.05 radians about its left by the sine of the frame times 0.0291, its pitch, and about its
    /// facing by the sine of the frame times 0.0515, its roll.
    fn rock() -> Rock {
        let sway = |rate: f32| Sway {
            angle: game_float::to_num(0.05).expect("0.05 is a number"),
            rate: game_float::to_num(rate).expect("a rate of a float is a number"),
        };
        Rock {
            pitch: sway(0.0291),
            roll: sway(0.0515),
        }
    }

    /// The chassis of `locomotor`, of the object of `geometry`, by its appearance: a thrust's, or
    /// its springs a frame's, the effects' step, its pitch limits in radians, and its ride: a
    /// wheel's bounce in radians a frame at its locomotor's speed, none of no bounce or no speed,
    /// its suspension of `HasSuspension`, its lowest its `MaximumWheelExtension` and its steer
    /// its `FrontWheelTurnAngle` in radians, and its body's half length and width, its geometry's
    /// radii; the air's sways, each none of no angle.
    fn of(locomotor: &Locomotor, geometry: Geometry) -> Result<Option<Chassis>, FloatError> {
        let chassis = &locomotor.chassis;
        let num = game_float::to_num;
        let radians = |degrees: f32| num(degrees.to_radians());
        let wheels = || -> Result<WheelRide, FloatError> {
            let bounce = (chassis.bounce != 0.0 && locomotor.speed > 0.0).then(|| {
                Ok::<_, FloatError>(Bounce {
                    kick: num(chassis.bounce.to_radians() / game_frames::PER_SECOND)?,
                    speed: num(locomotor.speed)?,
                })
            });
            let suspension = chassis.suspension;
            let suspension = suspension.has.then(|| {
                Ok::<_, FloatError>(Suspension {
                    lowest: num(suspension.extension)?,
                    steer: radians(suspension.turn_angle)?,
                })
            });
            Ok(WheelRide {
                bounce: bounce.transpose()?,
                suspension: suspension.transpose()?,
                length: num(geometry.major)?,
                width: num(geometry.minor_radius())?,
            })
        };
        let sway = |sway: IniSway| -> Result<Option<Sway>, FloatError> {
            if sway.angle == 0.0 {
                return Ok(None);
            }
            Ok(Some(Sway {
                angle: num(sway.angle)?,
                rate: num(sway.rate)?,
            }))
        };
        let ride = match locomotor.appearance {
            Appearance::Wheels => ChassisRide::Wheels(wheels()?),
            Appearance::Motorcycle => ChassisRide::Motorcycle(wheels()?),
            Appearance::Hover | Appearance::Wings => ChassisRide::Air(AirRide {
                speed_pitch: num(chassis.speed_pitch)?,
                speed_roll: num(chassis.speed_roll)?,
                climb_pitch: num(chassis.climb_pitch)?,
                rudder: sway(chassis.rudder)?,
                elevator: sway(chassis.elevator)?,
            }),
            Appearance::Treads => ChassisRide::Treads,
            Appearance::Thrust => return Self::thrust(chassis.thrust),
            Appearance::Other | Appearance::Legs => {
                unreachable!("a chassis rides treads, wheels or the air, or thrusts")
            }
        };
        Ok(Some(Chassis::Sprung(SprungChassis {
            pitch_stiffness: num(chassis.pitch_stiffness)?,
            roll_stiffness: num(chassis.roll_stiffness)?,
            pitch_damping: num(chassis.pitch_damping)?,
            roll_damping: num(chassis.roll_damping)?,
            axial_damping: num(chassis.axial_damping)?,
            forward_pitch: num(chassis.forward_pitch)?,
            lateral_roll: num(chassis.lateral_roll)?,
            accelerating: radians(chassis.accelerating)?,
            braking: radians(chassis.braking)?,
            ride,
            rock: None,
        })))
    }

    /// The chassis of `thrust`: its wobble, none of no rate, as `calcPhysicsXformThrust` wobbles
    /// only at one, and its roll; none of neither, which moves its drawing none.
    fn thrust(thrust: IniThrust) -> Result<Option<Chassis>, FloatError> {
        let num = game_float::to_num;
        let wobble = (thrust.wobble_rate != 0.0).then(|| {
            Ok::<_, FloatError>(Wobble {
                rate: num(thrust.wobble_rate)?,
                least: num(thrust.wobble_min)?,
                most: num(thrust.wobble_max)?,
            })
        });
        let wobble = wobble.transpose()?;
        if wobble.is_none() && thrust.roll == 0.0 {
            return Ok(None);
        }
        Ok(Some(Chassis::Thrust(ThrustChassis {
            wobble,
            roll: num(thrust.roll)?,
        })))
    }
}

#[cfg(test)]
mod tests;
