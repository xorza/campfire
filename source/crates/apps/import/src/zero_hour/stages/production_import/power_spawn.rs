use std::num::NonZeroU16;

use campfire_actions::{SpawnBorder, SpawnScatter};
use campfire_codec::TomlValue;
use campfire_common::DeclaredName;
use campfire_math::Num;
use serde::Serialize;

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::creation_list_ini::{Creation, IniSpread};
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::stages::production_import::power_level::{self, PowerLevel};

/// A cast that spawns units of its player at the point it is cast at: of its own level, or of the
/// first of `levels` whose tag its caster holds, each on open ground within `open_within` of its
/// place when it is given (09-zero-hour.md, A unit power is a spawn at the aim; 09-zero-hour.md, A
/// power's aim moves to passable ground).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PowerSpawn {
    pub(crate) own: SpawnedUnits,
    pub(crate) levels: Vec<PowerLevel<SpawnedUnits>>,
    pub(crate) open_within: Option<Num>,
}

/// The units of the type `unit_type` a spawn makes, as `shape` lays them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SpawnedUnits {
    pub(crate) unit_type: DeclaredName,
    pub(crate) shape: SpawnShape,
}

/// How many units a spawn makes, `count`, scattered as `scatter` says, or at the point with none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SpawnShape {
    pub(crate) count: NonZeroU16,
    pub(crate) scatter: Option<SpawnScatter>,
}

impl SpawnShape {
    /// `findPositionAround`'s rings' spacing, `ringSpacing`, and the radius of the sphere it
    /// tests each point by, both 5.
    const GAP: Num = Num::int(5);

    /// How `creation` lays its units: its count, from 1 to what a spawn holds, and its spread,
    /// its near radii in order, as `GameLogicRandomValueReal` draws between them either way;
    /// `Spawn` for another count, an offset, or a spread the engine does not hold.
    pub(crate) fn of(creation: &Creation) -> Result<Self, PowerDropCause> {
        let count = u16::try_from(creation.count)
            .ok()
            .and_then(NonZeroU16::new)
            .filter(|count| usize::from(count.get()) <= SpawnBorder::MOST)
            .ok_or(PowerDropCause::Spawn)?;
        if creation.offset != [0.0; 3] {
            return Err(PowerDropCause::Spawn);
        }
        Ok(Self {
            count,
            scatter: Self::scatter(creation.spread)?,
        })
    }

    /// The scatter of `spread`, none when it does not spread; `Spawn` for a radius the engine
    /// does not hold, or a near one past its far.
    fn scatter(spread: IniSpread) -> Result<Option<SpawnScatter>, PowerDropCause> {
        if !spread.spreads {
            return Ok(None);
        }
        let num = |value: f32| game_float::to_num(value).map_err(|_| PowerDropCause::Spawn);
        let [a, b] = [num(spread.near[0])?, num(spread.near[1])?];
        let scatter = SpawnScatter {
            near: [a.min(b), a.max(b)],
            far: num(spread.far)?,
            gap: Self::GAP,
        };
        if !scatter.holds() {
            return Err(PowerDropCause::Spawn);
        }
        Ok(Some(scatter))
    }
}

impl SpawnedUnits {
    /// The spawn as a list writes it, `[{ spawn = … }]`, on open ground within `open_within`.
    fn list(&self, open_within: Option<Num>) -> TomlValue {
        let SpawnShape { count, scatter } = self.shape;
        TomlValue::of(&[Spawn {
            spawn: SpawnTable {
                unit_type: &self.unit_type,
                count: (count.get() > 1).then_some(count),
                scatter,
                open_within,
            },
        }])
    }
}

/// A listed spawn, `{ spawn = { unit_type, count, scatter, open_within } }`.
#[derive(Debug, Serialize)]
struct Spawn<'a> {
    spawn: SpawnTable<'a>,
}

#[derive(Debug, Serialize)]
struct SpawnTable<'a> {
    unit_type: &'a DeclaredName,
    #[serde(skip_serializing_if = "Option::is_none")]
    count: Option<NonZeroU16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    scatter: Option<SpawnScatter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    open_within: Option<Num>,
}

impl PowerSpawn {
    /// Its `on_resolve`: its own spawn, or the first case of its levels that holds.
    pub(crate) fn on_resolve(&self) -> TomlValue {
        let levels: Vec<_> = (self.levels.iter())
            .map(|level| (&level.tag, level.then.list(self.open_within)))
            .collect();
        power_level::on_resolve(&self.own.list(self.open_within), &levels)
    }
}
