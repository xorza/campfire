use campfire_math::Vec3;
use campfire_script::{ScriptHandle, plain_script_arg};
use campfire_values::{Team, UnitType};

use crate::placed_unit::PlacedUnit;

/// A unit the map places at the start, as `ctx.map.units` lists it: its unit type, its team and
/// its point, which the map's file holds for every client, whether the unit still lives or not
/// (04-capabilities/00-overview.md, A script reads what the map places).
#[derive(Debug, Clone, Copy)]
pub(crate) struct MapUnit {
    pub(crate) unit_type: UnitType,
    pub(crate) team: Team,
    pub(crate) position: Vec3,
}

impl From<&PlacedUnit> for MapUnit {
    fn from(placed: &PlacedUnit) -> Self {
        Self {
            unit_type: placed.unit_type,
            team: placed.team,
            position: placed.position,
        }
    }
}

plain_script_arg!(MapUnit);

impl ScriptHandle for MapUnit {
    const NAME: &'static str = "MapUnit";
    const TITLE: &'static str = "Map unit, of `ctx.map.units`";
}
