use std::collections::BTreeMap;

use campfire_client_files::{AirRide, Bounce, Chassis, ChassisRide, ClientUnit, Sway, WheelRide};
use campfire_common::DeclaredName;

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::error::FloatError;
use crate::zero_hour::format::ini::locomotor_ini::{Appearance, IniSway, Locomotor, LocomotorIni};
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::format::ini::object_ini::geometry::Geometry;
use crate::zero_hour::format::{game_float, game_frames};
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::effect_drop_cause::EffectDropCause;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::rules::type_name::TypeName;

/// The chassis of the install's tracked, wheeled, hovering and winged units (02-engine-core.md, A
/// chassis follows the ground on springs; 02-engine-core.md, A chassis rides its locomotor's
/// way).
#[derive(Debug)]
pub(crate) struct ChassisImport;

impl ChassisImport {
    /// Names in `looks` the chassis of each object of `objects` whose first normal locomotor of
    /// `locomotors` has one, as `Drawable::calcPhysicsXform` moves the drawing of its current
    /// locomotor; one of a number the engine cannot hold goes, written to `losses`.
    pub(crate) fn name(
        objects: &ObjectIni,
        locomotors: &LocomotorIni,
        looks: &mut BTreeMap<DeclaredName, ClientUnit>,
        losses: &mut LossLog,
    ) -> Result<(), ZeroHourError> {
        for object in objects.objects() {
            let Some(look) = looks.get_mut(TypeName::of(object)?.declared()) else {
                continue;
            };
            let sprung = object
                .locomotors()
                .iter()
                .filter_map(|name| locomotors.get(name))
                .find(|locomotor| locomotor.sprung());
            if let Some(locomotor) = sprung {
                match Self::of(locomotor, object.geometry()) {
                    Ok(chassis) => look.chassis = Some(chassis),
                    Err(_) => losses.drop(Dropped::of(&object.name, EffectDropCause::Number)),
                }
            }
        }
        Ok(())
    }

    /// The chassis of `locomotor`, of the object of `geometry`: its springs a
    /// frame's, the effects' step, its pitch limits in radians, and its ride by its locomotor's
    /// appearance: a wheel's bounce in radians a frame at its locomotor's speed, none of no
    /// bounce or no speed, and its body's half length and width, its geometry's radii; the air's
    /// sways, each none of no angle.
    fn of(locomotor: &Locomotor, geometry: Geometry) -> Result<Chassis, FloatError> {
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
            Ok(WheelRide {
                bounce: bounce.transpose()?,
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
            Appearance::Other | Appearance::Thrust | Appearance::Legs => {
                unreachable!("a chassis rides treads, wheels or the air")
            }
        };
        Ok(Chassis {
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
        })
    }
}

#[cfg(test)]
mod tests;
