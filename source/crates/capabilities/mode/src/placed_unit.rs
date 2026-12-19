use std::collections::BTreeMap;

use campfire_common::{DeclaredName, PlayerSlot};
use campfire_math::{Num, Vec3};
use campfire_navigation::PathEnd;
use campfire_units::Variation;
use campfire_values::{PathId, Team, UnitType};

use crate::mode_data::ModeParam;

/// A unit of the map, names resolved: on its path, if it names one, turned by its angle in
/// degrees if it has a box body, of its variation, if it names one, of the name its map's
/// scripts call it by, if it has one, of its owner, the map's player of its player slot, if it has
/// one, and of its params.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedUnit {
    pub(crate) unit_type: UnitType,
    pub team: Team,
    pub(crate) path: Option<PlacedPath>,
    pub position: Vec3,
    pub(crate) angle: Num,
    pub(crate) variation: Option<Variation>,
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
