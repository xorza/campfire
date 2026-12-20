use std::collections::BTreeMap;

use campfire_common::{DeclaredName, PlayerSlot};
use campfire_math::{Num, Vec3};
use campfire_navigation::{OnRail, PathEnd, RailRun};
use campfire_sim::StableId;
use campfire_units::Variation;
use campfire_values::{PathId, Team, UnitType};

use crate::mode_data::ModeParam;

/// A unit of the map, names resolved: on its path, if it names one, or its rail, turned by its
/// angle in degrees if it has a box body, of its variation, if it names one, of the name its map's
/// scripts call it by, if it has one, of its owner, the map's player of its player slot, if it has
/// one, of its params, and dead from the start if it stands so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedUnit {
    pub(crate) unit_type: UnitType,
    pub team: Team,
    pub(crate) path: Option<PlacedPath>,
    pub(crate) rail: Option<PlacedRailcar>,
    pub position: Vec3,
    pub(crate) angle: Num,
    pub(crate) variation: Option<Variation>,
    pub(crate) dead: bool,
    pub(crate) name: Option<Box<str>>,
    pub owner: Option<PlayerSlot>,
    pub(crate) params: BTreeMap<DeclaredName, ModeParam>,
}

/// The path a placed unit is on, and the end it walks it from, if it walks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PlacedPath {
    pub(crate) path: PathId,
    pub(crate) from: Option<PathEnd>,
}

/// The rail line a placed railcar runs on, by its place in the map's list, the place among the
/// map's units of the engine it stands behind, its own for an engine, its place behind it, and how
/// far along the line its front stands as the match starts, its engine's at the line's start
/// (04-capabilities/navigation.md, A map's railcars couple by their order).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PlacedRailcar {
    pub(crate) rail: u32,
    pub(crate) engine: u64,
    pub(crate) place: u32,
    pub(crate) front: Num,
}

impl PlacedRailcar {
    /// The parts of its unit, on its rail behind the unit `engine_id`.
    pub(crate) const fn parts(self, engine_id: StableId) -> (OnRail, RailRun) {
        (
            OnRail::new(self.rail, engine_id, self.place),
            RailRun::placed(self.front, self.place == 0),
        )
    }
}
