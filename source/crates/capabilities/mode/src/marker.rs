use std::rc::Rc;

use campfire_geometry::{Bounds, Polygon};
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
        let bounds = self.bounds()?;
        let [min, max] = [bounds.min(), bounds.max()];
        let half = |axis: usize| (min[axis] + max[axis]) / Num::int(2);
        Some(Vec3::new(half(0), Num::ZERO, half(1)))
    }

    /// The corner of its region's bounds of the least `x` and `z`, on the ground; none for a
    /// marker of a point.
    pub(crate) fn min(&self) -> Option<Vec3> {
        self.bounds().map(|bounds| Self::ground(bounds.min()))
    }

    /// The corner of its region's bounds of the most `x` and `z`, on the ground; none for a
    /// marker of a point.
    pub(crate) fn max(&self) -> Option<Vec3> {
        self.bounds().map(|bounds| Self::ground(bounds.max()))
    }

    fn bounds(&self) -> Option<Bounds> {
        self.0.region.as_ref().map(Bounds::of)
    }

    const fn ground([x, z]: [Num; 2]) -> Vec3 {
        Vec3::new(x, Num::ZERO, z)
    }
}

plain_script_arg!(Marker);

impl ScriptHandle for Marker {
    const NAME: &'static str = "Marker";
    const TITLE: &'static str = "Marker, of `ctx.map.markers(tag)`";
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marker(position: Option<Vec3>, region: Option<Polygon>) -> Marker {
        Marker::new(MarkerInfo {
            name: ScriptText::from("a"),
            position,
            region,
            team: None,
            params: std::iter::empty().collect(),
        })
    }

    #[test]
    fn a_regions_marker_reads_its_bounds_and_its_center() {
        // The triangle (-2, 1), (4, 1), (1, 6): bounds from (-2, 1) to (4, 6), center (1, 3.5).
        let points = [[-2, 1], [4, 1], [1, 6]].map(|point| point.map(Num::int));
        let region = marker(None, Some(Polygon::new(points).unwrap()));
        let ground = |x: i64, z: i64| Vec3::new(Num::int(x), Num::ZERO, Num::int(z));
        assert_eq!(region.min(), Some(ground(-2, 1)));
        assert_eq!(region.max(), Some(ground(4, 6)));
        let center = Vec3::new(Num::ONE, Num::ZERO, Num::int(7) / Num::int(2));
        assert_eq!(region.center(), Some(center));
        // The center lies inside; (-2, 6), a corner of the bounds, does not.
        assert!(region.contains(center));
        assert!(!region.contains(ground(-2, 6)));
        // A point's marker has no region, so neither bounds nor a center, and holds no point.
        let point = marker(Some(center), None);
        assert_eq!(point.min(), None);
        assert_eq!(point.max(), None);
        assert_eq!(point.center(), None);
        assert!(!point.contains(center));
    }
}
