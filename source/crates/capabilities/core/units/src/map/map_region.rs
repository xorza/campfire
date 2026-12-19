use campfire_geometry::{Bounds, Polygon};
use campfire_math::{Num, Vec3};

/// A region of the map: the polygon a marker draws on the ground plane, and its bounds, whose
/// middle is its center, as `PolygonTrigger::getCenterPoint` takes it; and whether the mode watches
/// it, whose units it keeps from tick to tick (04-capabilities/games.md, A watched region knows who
/// came and who left).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapRegion {
    area: Polygon,
    bounds: Bounds,
    watched: bool,
}

impl MapRegion {
    pub fn new(area: Polygon, watched: bool) -> Self {
        Self {
            bounds: Bounds::of(&area),
            area,
            watched,
        }
    }

    pub const fn is_watched(&self) -> bool {
        self.watched
    }

    pub const fn bounds(&self) -> Bounds {
        self.bounds
    }

    /// Whether `at` lies in it, inside or on its edge, on the ground plane.
    pub fn contains(&self, at: Vec3) -> bool {
        self.bounds.contains(at) && self.area.holds_point([at.x, at.z])
    }

    /// The middle of its bounds, on the ground.
    pub fn center(&self) -> Vec3 {
        let [min, max] = [self.bounds.min(), self.bounds.max()];
        let middle = |axis: usize| (min[axis] + max[axis]) / Num::int(2);
        Vec3::new(middle(0), Num::ZERO, middle(1))
    }

    /// A radius about its center on the ground plane past which no point of it lies: the farther
    /// of its bounds' ends, a step over the root's rounding.
    pub fn radius(&self) -> Num {
        let center = self.center();
        let to = |[x, z]: [Num; 2]| center.distance(Vec3::new(x, Num::ZERO, z));
        to(self.bounds.min()).max(to(self.bounds.max())) + Num::EPSILON
    }
}

#[cfg(test)]
mod tests {
    use campfire_geometry::Polygon;
    use campfire_math::{Num, Vec3};

    use crate::map::map_region::MapRegion;

    #[test]
    fn a_region_holds_its_polygon_about_the_middle_of_its_bounds() {
        // The triangle (-2, 1), (4, 1), (1, 9): bounds from (-2, 1) to (4, 9), center (1, 5),
        // whose corners lie hypot(3, 4) = 5 off, and the step the root's rounding may cut.
        let points = [[-2, 1], [4, 1], [1, 9]].map(|point| point.map(Num::int));
        let region = MapRegion::new(Polygon::new(points).unwrap(), false);
        let ground = |x: i64, z: i64| Vec3::new(Num::int(x), Num::ZERO, Num::int(z));
        assert_eq!(region.bounds().min(), [Num::int(-2), Num::ONE]);
        assert_eq!(region.bounds().max(), [Num::int(4), Num::int(9)]);
        assert_eq!(region.center(), ground(1, 5));
        assert_eq!(region.radius(), Num::int(5) + Num::EPSILON);
        // Inside, on an edge, at any height; not at a corner of the bounds, nor past them.
        assert!(region.contains(region.center()));
        assert!(region.contains(ground(0, 1)));
        assert!(region.contains(Vec3::new(Num::ONE, Num::int(50), Num::int(5))));
        assert!(!region.contains(ground(-2, 9)));
        assert!(!region.contains(ground(1, 10)));
    }
}
