use std::collections::BTreeMap;
use std::num::NonZeroU8;

use campfire_actions::{ActionKeys, Targeting};
use campfire_airfields::RunEdge;
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::Number;

use crate::zero_hour::format::ini::object_ini::ini_gunship::IniGunship;
use crate::zero_hour::format::ini::object_ini::ini_gunship_deployment::{
    GunshipLocation, IniGunshipDeployment,
};
use crate::zero_hour::format::{game_float, game_frames};
use crate::zero_hour::looks::object_flight::ObjectFlight;
use crate::zero_hour::looks::portable_structure;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::combat_import::CombatImport;
use crate::zero_hour::stages::production_import::power_strike::{
    StrafeShot, StrikeFire, StrikeFormation, StrikeMissile, StrikeOrbit, StrikeRun, StrikeSecond,
};
use crate::zero_hour::stages::production_import::{ImportedAction, MadeSection};
use crate::zero_hour::types::import_names::{PlannedType, ProductionNames};

/// The run of a gunship power's deployment as its conversion plans it, before it types anything
/// (09-zero-hour.md, The Spectre Gunship is a run that orbits): the run, its gunship's type, and
/// its howitzer, if it fires one.
#[derive(Debug)]
pub(crate) struct GunshipRun<'r> {
    run: StrikeRun,
    gunship: PlannedType<'r>,
    howitzer: Option<PlannedHowitzer<'r>>,
}

/// A gunship's howitzer as its run's conversion plans it: the id of the drop its orbit casts, and
/// what the drop fires.
#[derive(Debug)]
struct PlannedHowitzer<'r> {
    action: DeclaredName,
    fires: HowitzerFire<'r>,
}

/// What a gunship's howitzer fires: its weapon's own projectile, of the type the drop flies, whose
/// end sets the weapon off, or of a weapon of no projectile, the weapon at once where the drop
/// reaches.
#[derive(Debug)]
enum HowitzerFire<'r> {
    Shell {
        drop: StrikeMissile,
        shell: Box<PlannedType<'r>>,
    },
    Burst(StrafeShot),
}

impl<'r> GunshipRun<'r> {
    /// The run of `deployment` of `rules`: its gunship, of a
    /// `SpectreGunshipUpdate` of the power and of the gattling in its contain, which its import
    /// carries, enters at the map's edge where the deployment makes it, as
    /// `SpectreGunshipDeploymentUpdate` sets it there, alone, and orbits its target as its update
    /// circles it. Its lead is none, as the deployment's pull past the edge by its own orbit
    /// radius, a field it never reads, is 0 in the game's zeroed module data. `NotAtLocation` for a
    /// deployment at the edge farthest from its building or nearest the aim; `Gunship` or
    /// `Howitzer` as they say, `Gunship` also for a spread below 0 or not finite.
    pub(crate) fn plan(
        rules: &'r ZeroHourRules,
        deployment: &IniGunshipDeployment,
    ) -> Result<Self, PowerDropCause> {
        let edge = match deployment.location {
            GunshipLocation::NearSource => RunEdge::NearSource,
            GunshipLocation::FarFromTarget => RunEdge::FarFromTarget,
            GunshipLocation::FarFromSource | GunshipLocation::NearTarget => {
                return Err(PowerDropCause::NotAtLocation);
            }
        };
        let object = deployment.gunship.as_deref();
        let object = object.and_then(|name| rules.objects.named(name));
        let object = object.ok_or(PowerDropCause::Gunship)?;
        let update = object
            .gunship()
            .filter(|update| update.power == deployment.power);
        let update = update.ok_or(PowerDropCause::Gunship)?;
        portable_structure::payload(rules, object).ok_or(PowerDropCause::Gunship)?;
        let gunship = PlannedType::of(object, rules).map_err(|_| PowerDropCause::Gunship)?;
        if !gunship.imported().flies_on_wings() {
            return Err(PowerDropCause::Gunship);
        }
        let howitzer = match update.howitzer.as_deref() {
            Some(weapon) => Some(PlannedHowitzer::of(rules, weapon)?),
            None => None,
        };
        let second = match &howitzer {
            // `GameLogicRandomValue` takes its bounds as `Int`s, so the offset is whole meters
            // within the spread cut toward 0.
            Some(howitzer) => Some(StrikeSecond {
                action: howitzer.action.clone(),
                spread: Self::distance(update.spread.trunc())?,
            }),
            None => None,
        };
        let run = StrikeRun {
            unit_type: gunship.name().declared().clone(),
            edge,
            lead: Num::ZERO,
            formation: StrikeFormation {
                count: NonZeroU8::MIN,
                spacing: Num::ZERO,
                converge: Num::ZERO,
                scatter: Num::ZERO,
            },
            drops: None,
            dive: None,
            orbit: Some(Self::orbit(update, second)?),
            delay_ms_max: None,
            open: None,
        };
        Ok(Self {
            run,
            gunship,
            howitzer,
        })
    }

    /// The orbit of `update`, its second `second`: its circle of `GunshipOrbitRadius`, led by its
    /// `OrbitInsertionSlope` held from 0.5 to 0.8, as the update holds it, for its `OrbitTime`;
    /// its mark within its `AttackAreaRadius` less its `TargetingReticleRadius` of its target; its
    /// look every `HowitzerFiringRate` about its mark within its reticle, for a unit past 0.75 of
    /// its radius from it, as `isFairDistanceFromShip` takes it; and its shot walking its
    /// `StrafingIncrement` a frame, and standing past its `HowitzerFollowLag` before its second
    /// fires, each in the game's `f32`. `Gunship` for a distance below 0 or not finite, or a time
    /// past what the game counts.
    fn orbit(
        update: &IniGunship,
        second: Option<StrikeSecond>,
    ) -> Result<StrikeOrbit, PowerDropCause> {
        let ms = |ms: u32| {
            let ms = i32::try_from(ms).map_err(|_| PowerDropCause::Gunship)?;
            let ms = game_time::of_ms(ms).map_err(|_| PowerDropCause::Gunship)?;
            Ok(Number::from(
                i64::try_from(ms).expect("a time of an `Int` of frames fits"),
            ))
        };
        // The update starts its firing rate at 10 frames.
        let every_ms = match update.every_ms {
            Some(every) => ms(every)?,
            None => Number::from(
                i64::try_from(game_time::frames_ms(10)).expect("ten frames' time fits"),
            ),
        };
        let frames = game_float::to_num(game_frames::PER_SECOND).expect("30 is a number");
        Ok(StrikeOrbit {
            radius: Self::distance(update.radius)?,
            lead: Self::distance(update.slope.clamp(0.5, 0.8))?,
            time_ms: ms(update.orbit_ms)?,
            fire: StrikeFire {
                reach: Self::distance(update.area - update.reticle)?,
                sight: Self::distance(update.reticle)?,
                clear: Self::distance(update.radius * 0.75)?,
                every_ms,
                speed: Self::distance(update.step)? * frames,
                lag_ms: ms(update.lag_ms)?,
                second,
            },
        })
    }

    /// The distance `value` of an update, in the game's `f32`; `Gunship` for one below 0 or not
    /// finite.
    fn distance(value: f32) -> Result<Num, PowerDropCause> {
        let value = game_float::to_num(value).ok();
        let value = value.filter(|&value| value >= Num::ZERO);
        value.ok_or(PowerDropCause::Gunship)
    }

    /// Makes its gunship's type and its shell's in `names`, and puts its howitzer's drop in
    /// `actions`: its run. `Gunship` for a gunship another object took the name of, and
    /// `Howitzer` for a shell another stage typed as a unit.
    pub(crate) fn typed(
        self,
        names: &mut ProductionNames<'r>,
        actions: &mut BTreeMap<DeclaredName, ImportedAction>,
    ) -> Result<StrikeRun, PowerDropCause> {
        names
            .admit(self.gunship)
            .map_err(|_| PowerDropCause::Gunship)?;
        if let Some(PlannedHowitzer { action, fires }) = self.howitzer {
            let made = match fires {
                HowitzerFire::Shell { drop, shell } => {
                    let flew = names.admit(*shell).map_err(|_| PowerDropCause::Howitzer)?;
                    if !flew.imported.is_projectile() {
                        return Err(PowerDropCause::Howitzer);
                    }
                    MadeSection::Shell(drop)
                }
                HowitzerFire::Burst(shot) => MadeSection::Strafe(shot),
            };
            let action_made = ImportedAction {
                keys: ActionKeys::new(Targeting::Point),
                made,
            };
            actions.insert(action, action_made);
        }
        Ok(self.run)
    }
}

impl<'r> PlannedHowitzer<'r> {
    /// The howitzer `weapon` of `rules`, as `SpectreGunshipUpdate` fires its
    /// `HowitzerWeaponTemplate` at a point by `createAndFireTempWeapon`: its drop, `shell_<weapon>`,
    /// fires the weapon's projectile there, whose end sets the weapon off, or of a weapon of no
    /// projectile sets it off there at once. `Howitzer` for a weapon of no file or that neither
    /// converts.
    fn of(rules: &'r ZeroHourRules, weapon: &str) -> Result<Self, PowerDropCause> {
        let action = ImportName::latin(weapon).id("shell");
        let action = action.map_err(|_| PowerDropCause::LongName)?;
        let ini = rules.weapons.get(weapon).ok_or(PowerDropCause::Howitzer)?;
        let Some(projectile) = ini.projectile.as_deref() else {
            let id = CombatImport::payload_id(weapon, rules).ok_or(PowerDropCause::Howitzer)?;
            let shot = StrafeShot {
                weapon: id,
                payload: weapon.to_owned(),
            };
            return Ok(Self {
                action,
                fires: HowitzerFire::Burst(shot),
            });
        };
        let object = rules.objects.named(projectile);
        let object = object.ok_or(PowerDropCause::Howitzer)?;
        let flight = ObjectFlight::of(object, &rules.locomotors);
        let flight = flight.ok_or(PowerDropCause::Howitzer)?;
        let gravity = rules.game_data.gravity;
        let flight = flight.projectile(ini, object, &rules.names, gravity);
        let flight = flight.map_err(|_| PowerDropCause::Howitzer)?;
        let id = CombatImport::shell_id(weapon, rules).ok_or(PowerDropCause::Howitzer)?;
        let shell = PlannedType::projectile(object, flight, rules);
        let shell = shell.map_err(|_| PowerDropCause::Howitzer)?;
        let drop = StrikeMissile {
            missile: shell.name().declared().clone(),
            count: NonZeroU8::MIN,
            weapon: id,
            payload: weapon.to_owned(),
        };
        Ok(Self {
            action,
            fires: HowitzerFire::Shell {
                drop,
                shell: Box::new(shell),
            },
        })
    }
}
