use std::rc::Rc;

use campfire_geometry::Polygon;
use campfire_math::{Num, Vec3};
use campfire_script::{ScriptHandle, ScriptMap, ScriptText, plain_script_arg};
use campfire_values::Team;

/// A marker of the map, as `ctx.map.markers(tag)` lists it: a handle on its names resolved.
#[derive(Debug, Clone)]
pub struct Marker(Rc<MarkerInfo>);

/// What a marker holds: its name, its point or its region and its team if it names them, and its
/// params as scripts read them.
#[derive(Debug)]
pub struct MarkerInfo {
    pub name: ScriptText,
    pub position: Option<Vec3>,
    pub region: Option<Polygon>,
    pub team: Option<Team>,
    pub(crate) params: ScriptMap,
}

impl Marker {
    pub fn new(info: MarkerInfo) -> Self {
        Self(Rc::new(info))
    }

    pub(crate) fn info(&self) -> &MarkerInfo {
        &self.0
    }

    /// Whether `at` lies in its region, inside it or on its edge, on the ground plane; false for a
    /// marker of a point.
    pub(crate) fn contains(&self, at: Vec3) -> bool {
        (self.0.region.as_ref()).is_some_and(|region| region.holds_point([at.x, at.z]))
    }

    /// The middle of its region's bounds on the ground plane, as a trigger area's center
    /// (`PolygonTrigger::getCenterPoint`); none for a marker of a point.
    pub(crate) fn center(&self) -> Option<Vec3> {
        let points = self.0.region.as_ref()?.points();
        let mut low = points[0];
        let mut high = points[0];
        for point in points {
            for axis in 0..2 {
                low[axis] = low[axis].min(point[axis]);
                high[axis] = high[axis].max(point[axis]);
            }
        }
        let half = |axis: usize| (low[axis] + high[axis]) / Num::int(2);
        Some(Vec3::new(half(0), Num::ZERO, half(1)))
    }
}

plain_script_arg!(Marker);

impl ScriptHandle for Marker {
    const NAME: &'static str = "Marker";
    const TITLE: &'static str = "Marker, of `ctx.map.markers(tag)`";
}
