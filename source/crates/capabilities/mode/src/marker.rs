use std::rc::Rc;

use campfire_math::Vec3;
use campfire_script::HandleHolds;
use campfire_script::{ScriptHandle, ScriptMap, ScriptText, plain_script_arg};
use campfire_units::MapRegion;
use campfire_values::{RegionId, Team};

/// A marker of the map, as `ctx.map.markers(tag)` lists it: a handle on its names resolved.
#[derive(Debug, Clone)]
pub struct Marker(Rc<MarkerInfo>);

/// What a marker holds: its name, its point or its region and its team if it names them, and its
/// params as scripts read them.
#[derive(Debug)]
pub struct MarkerInfo {
    pub name: ScriptText,
    pub position: Option<Vec3>,
    pub region: Option<MarkerRegion>,
    pub team: Option<Team>,
    pub(crate) params: ScriptMap,
}

/// The region a marker draws, with its id among the map's.
#[derive(Debug)]
pub struct MarkerRegion {
    pub id: RegionId,
    pub area: MapRegion,
}

impl Marker {
    pub fn new(info: MarkerInfo) -> Self {
        Self(Rc::new(info))
    }

    pub(crate) fn info(&self) -> &MarkerInfo {
        &self.0
    }

    /// The region it draws; none for a marker of a point.
    pub(crate) fn region(&self) -> Option<&MarkerRegion> {
        self.0.region.as_ref()
    }

    /// The point `point` reads of its region; none for a marker of a point.
    pub(crate) fn place(&self, point: impl FnOnce(&MapRegion) -> Vec3) -> Option<Vec3> {
        self.region().map(|region| point(&region.area))
    }
}

plain_script_arg!(Marker);

impl ScriptHandle for Marker {
    const NAME: &'static str = "Marker";
    const TITLE: &'static str = "Marker, of `ctx.map.markers(tag)`";
    const HOLDS: HandleHolds = HandleHolds::Data;
}
