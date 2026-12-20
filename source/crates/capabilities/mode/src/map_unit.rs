use campfire_common::StableNumber;
use campfire_math::Vec3;
use campfire_script::{HandleHolds, ScriptHandle, ScriptMap, ScriptText, plain_script_arg};
use campfire_sim::StableId;
use campfire_values::{Team, UnitType};

use crate::mode_data::ModeParam;
use crate::placed_unit::PlacedUnit;

/// A unit the map places at the start, as `ctx.map.units` lists it: its unit type, its team, its
/// point, which the map's file holds for every client, whether the unit still lives or not, the
/// stable id the load set aside for it, which the start spawns it with, the name its map's scripts
/// call it by, if it has one, and its params as scripts read them
/// (04-capabilities/00-overview.md, A script reads what the map places).
#[derive(Debug, Clone)]
pub(crate) struct MapUnit {
    pub(crate) unit_type: UnitType,
    pub(crate) team: Team,
    pub(crate) position: Vec3,
    pub(crate) id: StableId,
    pub(crate) name: Option<ScriptText>,
    pub(crate) params: ScriptMap,
}

impl MapUnit {
    /// The map's unit `placed`, the map's `at`th, of the map's units whose ids run from `first`.
    pub(crate) fn of(first: StableId, at: u64, placed: &PlacedUnit) -> Self {
        Self {
            unit_type: placed.unit_type,
            team: placed.team,
            position: placed.position,
            id: Self::id_of(first, at),
            name: placed.name.as_deref().map(ScriptText::from),
            params: ModeParam::table(&placed.params),
        }
    }

    /// The stable id of the map's unit of place `at`, of the map's units whose ids run from
    /// `first`, in the map's order.
    pub(crate) fn id_of(first: StableId, at: u64) -> StableId {
        let id = first
            .get()
            .checked_add(at)
            .expect("the load set the map's ids aside");
        StableId::from(StableNumber::new(id))
    }
}

plain_script_arg!(MapUnit);

impl ScriptHandle for MapUnit {
    const NAME: &'static str = "MapUnit";
    const TITLE: &'static str = "Map unit, of `ctx.map.units`";
    const HOLDS: HandleHolds = HandleHolds::Data;
}
