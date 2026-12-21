use std::num::NonZeroU8;

use campfire_abilities::CastData;
use campfire_actions::{ActionKeys, ListHook};
use campfire_airfields::{DropActionData, RunEdge, RunEnd, RunOpenData};
use campfire_codec::{TomlTable, TomlValue};
use campfire_combat::DeathActionData;
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_projectiles::{
    FallDrag, FreeFallData, ProjectileData, ProjectileDeliveryData, ProjectileFlightData,
    ProjectileHits,
};
use campfire_values::Number;
use serde::Serialize;

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::deliver_payload_ini::IniDeliverPayload;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::combat_import::death_fire::Detonation;
use crate::zero_hour::stages::production_import::power_level::{self, PowerLevel};

/// The section of a special power the import converts to a strike from the air
/// (09-zero-hour.md, A strike power is a cast of a run): a cast at a point anywhere whose
/// list sends its runs there, as `DeliverPayloadNugget` sends its transports, those of the first
/// of its levels whose tag its caster holds, else its own, as `OCLSpecialPower::findOCL` takes
/// the first `UpgradeOCL` whose science its player has (09-zero-hour.md, A strike's level
/// is the first case its caster's tags hold).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PowerStrike {
    runs: Vec<StrikeRun>,
    levels: Vec<PowerLevel<Vec<StrikeRun>>>,
}

/// A strike's run as data writes it, `run = { unit_type, edge, lead, formation, drops, dive,
/// orbit, delay_ms_max, open }`: its transport's type, the point of the play area's edge it enters
/// at, the side nearest its source left out, how far back of it, its formation, its drops, its
/// dive, its orbit, each none for none, the most a transport waits, none for none, and the ground
/// its aim moves to, none for none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct StrikeRun {
    pub(crate) unit_type: DeclaredName,
    #[serde(skip_serializing_if = "StrikeRun::near_source")]
    pub(crate) edge: RunEdge,
    pub(crate) lead: Num,
    pub(crate) formation: StrikeFormation,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) drops: Option<StrikeDrops>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) dive: Option<StrikeDive>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) orbit: Option<StrikeOrbit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) delay_ms_max: Option<Number>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) open: Option<RunOpenData>,
}

/// A run's dive as data writes it: from how far off its target it dives to how far, and its
/// strafe, none for none (04-capabilities/airfields.md, A run may dive and strafe).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct StrikeDive {
    pub(crate) start: Num,
    pub(crate) end: Num,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) strafe: Option<StrikeStrafe>,
}

/// A run's orbit as data writes it: the radius of the circle its aircraft flies about its target,
/// the share of the way out it leads it by, how long it circles, and its fire
/// (04-capabilities/airfields.md, A run may orbit).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct StrikeOrbit {
    pub(crate) radius: Num,
    pub(crate) lead: Num,
    pub(crate) time_ms: Number,
    pub(crate) fire: StrikeFire,
}

/// An orbit's fire as data writes it: how far its mark goes from its target, how far about it its
/// aircraft looks, how near the aircraft it passes a unit over, the time between two looks, the
/// meters a second its shot walks, the time its shot stands before its second fires, and its
/// second, none for none (04-capabilities/airfields.md, An orbit fires at its mark).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct StrikeFire {
    pub(crate) reach: Num,
    pub(crate) sight: Num,
    pub(crate) clear: Num,
    pub(crate) every_ms: Number,
    pub(crate) speed: Num,
    pub(crate) lag_ms: Number,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) second: Option<StrikeSecond>,
}

/// An orbit's second weapon as data writes it: the drop its aircraft casts at its shot, and the
/// most whole meters the cast strays on each axis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct StrikeSecond {
    pub(crate) action: DeclaredName,
    pub(crate) spread: Num,
}

/// A dive's strafe as data writes it: the action each transport casts as it dives, the time
/// between two, and how far along its heading the strafe walks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct StrikeStrafe {
    pub(crate) action: DeclaredName,
    pub(crate) every_ms: Number,
    pub(crate) length: Num,
}

/// The strafe action of a strike's transport, which it casts at each strafe's point: a drop whose
/// resolve sets off `weapon`, the attack of the game's weapon `payload`, there, as
/// `DeliverPayloadAIUpdate` fires its `StrafingWeaponSlot` at the point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StrafeShot {
    pub(crate) weapon: DeclaredName,
    pub(crate) payload: String,
}

/// A run's formation as data writes it: its count of transports, their spacing, how far their
/// drops close on the lead's, and the scatter of every drop but the lead's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct StrikeFormation {
    pub(crate) count: NonZeroU8,
    pub(crate) spacing: Num,
    pub(crate) converge: Num,
    pub(crate) scatter: Num,
}

/// A run's drops as data writes them: the drop action each transport casts, how many times, the
/// time between two, its doors' delay, none for none, its reach and how much earlier it opens
/// while it closes in, its tries, and how it ends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct StrikeDrops {
    pub(crate) action: DeclaredName,
    pub(crate) count: Number,
    pub(crate) every_ms: Number,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) door_ms: Option<Number>,
    pub(crate) reach: Num,
    pub(crate) early: Num,
    pub(crate) tries: Number,
    pub(crate) ends: RunEnd,
}

/// The drop action of a strike, which a transport casts at each drop: of no field but its
/// delivery, a projectile of the bomb's type that falls from the transport
/// (04-capabilities/airfields.md, A drop is an action cast at the run's target).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StrikeDrop {
    pub(crate) bomb: DeclaredName,
}

/// The drop action of a strike whose payload rides parachutes: of no delivery, its `on_resolve`
/// spawns its rider inside a new parachute where its transport is, which sinks to the point the
/// drop reached when `directly`, else straight down, as `DeliverPayloadNugget` puts each item in a
/// new `PutInContainer` object and `ParachuteDirectly` aims it (04-capabilities/interaction.md, A
/// parachute is a flying container).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StrikeParadrop {
    pub(crate) rider: DeclaredName,
    pub(crate) parachute: DeclaredName,
    pub(crate) directly: bool,
}

/// The drop action of a strike whose payload is visible missiles: its delivery, `count`
/// projectiles of the type `missile` from the transport toward the drop's point, whose end sets
/// off `weapon`, the attack of the game's weapon `payload`, as `DeliverPayloadAIUpdate` fires each
/// visible item at the target with `VisiblePayloadWeaponTemplate` (09-zero-hour.md, A
/// visible payload is the drop's missiles).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StrikeMissile {
    pub(crate) missile: DeclaredName,
    pub(crate) count: NonZeroU8,
    pub(crate) weapon: DeclaredName,
    pub(crate) payload: String,
}

/// A paradrop's effect as data writes it, `{ spawn = { unit_type, inside }, to = "source" }`.
#[derive(Debug, Serialize)]
struct Parachuted<'a> {
    spawn: ParachutedSpawn<'a>,
    to: &'static str,
}

#[derive(Debug, Serialize)]
struct ParachutedSpawn<'a> {
    unit_type: &'a DeclaredName,
    inside: Inside<'a>,
}

/// A spawn's container as data writes it, `{ unit_type, to_reached }`.
#[derive(Debug, Serialize)]
struct Inside<'a> {
    unit_type: &'a DeclaredName,
    to_reached: bool,
}

/// What a strike's run takes of its transport: its type, its doors' delay in milliseconds, and the
/// drop action it casts.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StrikeTransport {
    pub(crate) unit_type: DeclaredName,
    pub(crate) door_ms: f32,
    pub(crate) drop: DeclaredName,
}

/// A listed run, `{ run = { … } }`, which applies at the point the cast reached.
#[derive(Debug, Serialize)]
struct Run<'a> {
    run: &'a StrikeRun,
}

impl<'a> Run<'a> {
    /// Each of `runs` listed.
    fn listed(runs: &'a [StrikeRun]) -> Vec<Self> {
        runs.iter().map(|run| Self { run }).collect()
    }
}

impl PowerStrike {
    /// The strike that sends `runs`, or those of the first of `levels` whose tag its caster holds.
    pub(crate) fn new(runs: Vec<StrikeRun>, levels: Vec<PowerLevel<Vec<StrikeRun>>>) -> Self {
        assert!(!runs.is_empty(), "a strike sends a run");
        assert!(
            levels.iter().all(|level| !level.then.is_empty()),
            "a level sends a run"
        );
        Self { runs, levels }
    }

    /// Its table under `[actions]`: `keys`, a cast's section, and its runs at the point it
    /// reached, or the first case of its levels that holds.
    pub(crate) fn table(&self, keys: &ActionKeys) -> TomlTable {
        let mut table = keys.table(&CastData {});
        let levels: Vec<_> = (self.levels.iter())
            .map(|level| (&level.tag, StrikeRun::list(&level.then)))
            .collect();
        let on_resolve = power_level::on_resolve(&StrikeRun::list(&self.runs), &levels);
        ListHook::OnResolve.insert(&mut table, on_resolve);
        table
    }
}

impl StrikeRun {
    /// The run of `deliver`, a nugget of `count` drops, of `transport`, from the play area's
    /// `edge`: its transports enter `1.5 × DeliveryDistance` back, in its formation, its scatter
    /// its `WeaponErrorRadius` past 1 and none below, each waiting up to `DelayDeliveryMax`, and
    /// drop `count` times, every `DropDelay`, within
    /// `DeliveryDistance`, or `PreOpenDistance` more as they close in, trying `MaxAttempts` times,
    /// then go at once at `SelfDestructObject`, else fly off, as `DeliverPayloadNugget::create`
    /// and `DeliverPayloadAIUpdate` fly them (09-zero-hour.md, A strike power is a cast of
    /// a run). `StrikeNumber` for a number the engine does not hold: a count of no transport or
    /// of more than 255, of no drop, a negative distance or count of tries, or a time of no
    /// count of frames.
    pub(crate) fn of(
        deliver: &IniDeliverPayload,
        count: i32,
        transport: StrikeTransport,
        edge: RunEdge,
    ) -> Result<Self, PowerDropCause> {
        let number = |value: f32| {
            game_float::to_num(value)
                .ok()
                .filter(|&value| value >= Num::ZERO)
                .ok_or(PowerDropCause::StrikeNumber)
        };
        let ms = |ms: f32| {
            let ms = game_time::of_duration(ms).map_err(|_| PowerDropCause::StrikeNumber)?;
            Ok(Number::from(
                i64::try_from(ms).expect("a time of an `Int` of frames fits"),
            ))
        };
        let count = (count > 0)
            .then(|| Number::from(i64::from(count)))
            .ok_or(PowerDropCause::StrikeNumber)?;
        let formation = StrikeFormation {
            count: u8::try_from(deliver.formation_size)
                .ok()
                .and_then(NonZeroU8::new)
                .ok_or(PowerDropCause::StrikeNumber)?,
            spacing: number(deliver.formation_spacing)?,
            converge: number(deliver.convergence)?,
            scatter: if deliver.error_radius > 1.0 {
                number(deliver.error_radius)?
            } else {
                Num::ZERO
            },
        };
        let tries = i64::from(deliver.max_attempts);
        let drops = StrikeDrops {
            action: transport.drop,
            count,
            every_ms: ms(deliver.drop_delay_ms)?,
            door_ms: Some(ms(transport.door_ms)?).filter(|door| *door != Number::from(0)),
            reach: number(deliver.distance)?,
            early: number(deliver.pre_open_distance)?,
            tries: (tries >= 0)
                .then(|| Number::from(tries))
                .ok_or(PowerDropCause::StrikeNumber)?,
            ends: if deliver.self_destructs {
                RunEnd::Vanishes
            } else {
                RunEnd::FliesOff
            },
        };
        Ok(Self {
            unit_type: transport.unit_type,
            edge,
            lead: number(1.5 * deliver.distance)?,
            formation,
            drops: Some(drops),
            dive: None,
            orbit: None,
            delay_ms_max: Some(ms(deliver.delay_max_ms)?).filter(|most| *most != Number::from(0)),
            open: None,
        })
    }

    /// `runs` as a list writes them, `[{ run = … }, …]`, each at the point or the unit its list
    /// reached.
    pub(crate) fn list(runs: &[Self]) -> TomlValue {
        TomlValue::of(&Run::listed(runs))
    }

    /// Whether `edge` is the side nearest the source, which data leaves out.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `skip_serializing_if` passes the field by reference"
    )]
    const fn near_source(edge: &RunEdge) -> bool {
        matches!(edge, RunEdge::NearSource)
    }
}

/// The death action of a strike's bomb that makes a gas as it dies (09-zero-hour.md, A
/// bomb's gas is its death's delivery): of no target, of every death, delivering the gas's falling
/// projectile type from where the bomb died, as `CreateObjectDie` makes it there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StrikeGas {
    pub(crate) gas: DeclaredName,
}

impl StrikeGas {
    /// Its table under `[actions]`: `keys`, a death's section, and its gas's delivery.
    pub(crate) fn table(&self, keys: &ActionKeys) -> TomlTable {
        let delivery = ProjectileDeliveryData::one(self.gas.clone());
        keys.table_delivering(&DeathActionData::default(), &delivery)
    }
}

impl StrikeMissile {
    /// Its table under `[actions]`: `keys`, a drop's section, its missiles' delivery, and the
    /// detonation of its weapon at the point each ends.
    pub(crate) fn table(&self, keys: &ActionKeys) -> TomlTable {
        let delivery = ProjectileDeliveryData {
            count: self.count,
            ..ProjectileDeliveryData::one(self.missile.clone())
        };
        let mut table = keys.table_delivering(&DropActionData {}, &delivery);
        let detonation = Detonation::of(&self.weapon, false);
        ListHook::OnEnd.insert(&mut table, TomlValue::of(&[detonation]));
        table
    }
}

impl StrafeShot {
    /// Its table under `[actions]`: `keys`, a drop's section, and the detonation of its weapon
    /// at the point it reached.
    pub(crate) fn table(&self, keys: &ActionKeys) -> TomlTable {
        let mut table = keys.table(&DropActionData {});
        let detonation = Detonation::of(&self.weapon, false);
        ListHook::OnResolve.insert(&mut table, TomlValue::of(&[detonation]));
        table
    }
}

impl StrikeParadrop {
    /// Its table under `[actions]`: `keys`, a drop's section, and its rider's spawn.
    pub(crate) fn table(&self, keys: &ActionKeys) -> TomlTable {
        let mut table = keys.table(&DropActionData {});
        let spawn = Parachuted {
            spawn: ParachutedSpawn {
                unit_type: &self.rider,
                inside: Inside {
                    unit_type: &self.parachute,
                    to_reached: self.directly,
                },
            },
            to: "source",
        };
        ListHook::OnResolve.insert(&mut table, TomlValue::of(&[spawn]));
        table
    }
}

impl StrikeDrop {
    /// The flight of `bomb`, an object that falls by itself, under the game's gravity of `rules`,
    /// in units a second squared: from rest, slowed as `drag` says, its speed tending to its
    /// gravity over its `AerodynamicFriction`, until it is below its `HeightDieUpdate`'s
    /// `TargetHeight`, over the structures under it too of `TargetHeightIncludesStructures`,
    /// hitting nothing on its way, as `PhysicsBehavior` drops it (04-capabilities/actions.md, A
    /// dropped bomb falls from rest; 04-capabilities/actions.md, A fall may end over the structures
    /// under it); `Bomb` for an object of a locomotor, of no height death, of no air friction,
    /// which gives its type its speed, or of a fall the engine does not hold.
    pub(crate) fn fall(
        bomb: &IniObject,
        rules: &ZeroHourRules,
        drag: FallDrag,
    ) -> Result<ProjectileData, PowerDropCause> {
        let gravity = rules.game_data.gravity;
        let die = bomb.height_die().ok_or(PowerDropCause::Bomb)?;
        let friction = bomb.aerodynamic_friction();
        if !bomb.locomotors().is_empty() || friction <= 0.0 {
            return Err(PowerDropCause::Bomb);
        }
        let num = |value: f32| game_float::to_num(value).map_err(|_| PowerDropCause::Bomb);
        let fall = FreeFallData::new(num(-gravity)?, num(die.target_height)?)
            .map_err(|_| PowerDropCause::Bomb)?
            .drag(drag);
        let fall = if die.counts_structures {
            fall.over(rules.names.structures.clone())
        } else {
            fall
        };
        ProjectileData::new(
            num(-gravity / friction)?,
            Num::ZERO,
            ProjectileHits::Nothing,
            ProjectileFlightData::Fall(fall),
        )
        .map_err(|_| PowerDropCause::Bomb)
    }

    /// Its table under `[actions]`: `keys`, a drop's section, and its bomb's delivery.
    pub(crate) fn table(&self, keys: &ActionKeys) -> TomlTable {
        let delivery = ProjectileDeliveryData::one(self.bomb.clone());
        keys.table_delivering(&DropActionData {}, &delivery)
    }
}
