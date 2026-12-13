use std::num::NonZeroU8;

use campfire_abilities::CastData;
use campfire_actions::ActionKeys;
use campfire_airfields::{DropActionData, RunEnd};
use campfire_codec::{TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_projectiles::{
    FreeFallData, ProjectileData, ProjectileDeliveryData, ProjectileFlightData, ProjectileHits,
};
use campfire_values::Number;
use serde::Serialize;

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::deliver_payload_ini::{IniDeliverPayload, IniDeliveryPayload};
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::rules::game_time;

/// The section of a special power the import converts to a strike from the air
/// (strikes-from-the-air.md, A strike power is a cast of a run): a cast at a point anywhere whose
/// list sends its run there, as `DeliverPayloadNugget` sends its transports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PowerStrike {
    run: StrikeRun,
}

/// A strike's run as data writes it, `run = { unit_type, lead, formation, drops, delay_ms_max }`:
/// its transport's type, how far back of the play area's edge it enters, its formation, its
/// drops, and the most a transport waits, none for none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct StrikeRun {
    pub(crate) unit_type: DeclaredName,
    pub(crate) lead: Num,
    pub(crate) formation: StrikeFormation,
    pub(crate) drops: StrikeDrops,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) delay_ms_max: Option<Number>,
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
/// (strikes-from-the-air.md, A drop is an action cast at the run's target).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StrikeDrop {
    pub(crate) bomb: DeclaredName,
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

impl PowerStrike {
    /// The strike that sends `run`.
    pub(crate) const fn new(run: StrikeRun) -> Self {
        Self { run }
    }

    /// Its table under `[actions]`: `keys`, a cast's section, and its run at the point it
    /// reached.
    pub(crate) fn table(&self, keys: &ActionKeys) -> TomlTable {
        let mut table = keys.table(&CastData {});
        let on_resolve = [Run { run: &self.run }];
        table.insert("on_resolve".to_owned(), TomlValue::of(&on_resolve));
        table
    }
}

impl StrikeRun {
    /// The run of `deliver`, a nugget of the one payload `payload`, of `transport`: its transports
    /// enter `1.5 × DeliveryDistance` back, in its formation, its scatter its `WeaponErrorRadius` past 1 and none below, each waiting up to
    /// `DelayDeliveryMax`, and drop their payload's count, every `DropDelay`, within
    /// `DeliveryDistance`, or `PreOpenDistance` more as they close in, trying `MaxAttempts` times,
    /// then go at once at `SelfDestructObject`, else fly off, as `DeliverPayloadNugget::create`
    /// and `DeliverPayloadAIUpdate` fly them (strikes-from-the-air.md, A strike power is a cast of
    /// a run). `StrikeNumber` for a number the engine does not hold: a count of no transport or
    /// of more than 255, of no payload, a negative distance or count of tries, or a time of no
    /// count of frames.
    pub(crate) fn of(
        deliver: &IniDeliverPayload,
        payload: &IniDeliveryPayload,
        transport: StrikeTransport,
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
        let count = |count: i32| {
            (count > 0)
                .then(|| Number::from(i64::from(count)))
                .ok_or(PowerDropCause::StrikeNumber)
        };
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
            count: count(payload.count)?,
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
            lead: number(1.5 * deliver.distance)?,
            formation,
            drops,
            delay_ms_max: Some(ms(deliver.delay_max_ms)?).filter(|most| *most != Number::from(0)),
        })
    }
}

impl StrikeDrop {
    /// The flight of `bomb`, an object that falls by itself, under the game's `gravity`, in units
    /// a second squared: from rest, its speed tending to its gravity over its
    /// `AerodynamicFriction`, until it is below its `HeightDieUpdate`'s `TargetHeight`, hitting
    /// nothing on its way, as `PhysicsBehavior` drops it (strikes-from-the-air.md, A dropped bomb
    /// falls from rest); `Bomb` for an object of a locomotor, of no height death, of no air
    /// friction, or of a fall the engine does not hold.
    pub(crate) fn fall(bomb: &IniObject, gravity: f32) -> Result<ProjectileData, PowerDropCause> {
        let die = bomb.height_die().ok_or(PowerDropCause::Bomb)?;
        let friction = bomb.aerodynamic_friction();
        if !bomb.locomotors().is_empty() || friction <= 0.0 {
            return Err(PowerDropCause::Bomb);
        }
        let num = |value: f32| game_float::to_num(value).map_err(|_| PowerDropCause::Bomb);
        let fall = FreeFallData::new(num(-gravity)?, num(die.target_height)?)
            .map_err(|_| PowerDropCause::Bomb)?;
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
