/// A water area of a map, a polygon trigger the game marks as water (`PolygonTrigger`): its
/// height, its first point's, which the game takes for the whole area (`TerrainLogic::getWaterHandle`),
/// its points on the game's ground plane, in whole units, in the file's order, one at least, and
/// how it is drawn; and its points' least and most on each axis, which bound the points it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WaterArea {
    height: i32,
    points: Vec<[i32; 2]>,
    kind: WaterKind,
    bounds: [[i32; 2]; 2],
}

/// How a water area is drawn: as standing water over its polygon, or as a river, a strip whose
/// crossings pair its points outward from the point `start` and the one after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WaterKind {
    Standing,
    River { start: usize },
}

impl WaterArea {
    /// The area of `points`, one at least, `height` high, drawn as `kind`.
    pub(crate) fn new(height: i32, points: Vec<[i32; 2]>, kind: WaterKind) -> Self {
        assert!(!points.is_empty(), "a water area has a point");
        let mut bounds = [points[0]; 2];
        for point in &points {
            for axis in 0..2 {
                bounds[0][axis] = bounds[0][axis].min(point[axis]);
                bounds[1][axis] = bounds[1][axis].max(point[axis]);
            }
        }
        Self {
            height,
            points,
            kind,
            bounds,
        }
    }

    pub(crate) const fn height(&self) -> i32 {
        self.height
    }

    pub(crate) fn points(&self) -> &[[i32; 2]] {
        &self.points
    }

    pub(crate) const fn kind(&self) -> WaterKind {
        self.kind
    }

    /// Whether its polygon holds `point`, as `PolygonTrigger::pointInTrigger` tests it: within its
    /// points' bounds, an odd count of its edges, but those along a row, crossing the ray from
    /// the point east, an edge crossing at or past the point where one end lies below its row and
    /// the other at or above it; each crossing compared exactly, where the game's float may round.
    pub(crate) fn holds(&self, point: [i32; 2]) -> bool {
        let [low, high] = self.bounds;
        if (0..2).any(|axis| point[axis] < low[axis] || point[axis] > high[axis]) {
            return false;
        }
        let [x, y] = point.map(i64::from);
        let count = self.points.len();
        let mut inside = false;
        for at in 0..count {
            let [x1, y1] = self.points[at].map(i64::from);
            let [x2, y2] = self.points[(at + 1) % count].map(i64::from);
            if y1 == y2 || (y1 < y && y2 < y) || (y1 >= y && y2 >= y) || (x1 < x && x2 < x) {
                continue;
            }
            // `x1 + (x2 − x1)(y − y1) / (y2 − y1) ≥ x`, times the edge's rise, flipped when it falls.
            let (rise, run) = (y2 - y1, (x2 - x1) * (y - y1) + (x1 - x) * (y2 - y1));
            if (rise > 0 && run >= 0) || (rise < 0 && run <= 0) {
                inside = !inside;
            }
        }
        inside
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_area_holds_a_point_by_its_edges_crossings() {
        // A triangle (0, 0), (20, 0), (0, 20): its edge from (20, 0) to (0, 20) crosses row 10 at
        // x 10, so (10, 10), on it, is held, and (11, 10) not. Its edge along x 0 crosses each
        // row at x 0, at or past a point on it, so (0, 19) counts both edges, an even count, and
        // is not held, where (1, 19) is. Its edge along row 0 is passed over and no edge ends
        // below that row, so (5, 0) is not held.
        let area = WaterArea::new(7, vec![[0, 0], [20, 0], [0, 20]], WaterKind::Standing);
        assert!(area.holds([10, 10]));
        assert!(!area.holds([11, 10]));
        assert!(!area.holds([0, 19]));
        assert!(area.holds([1, 19]));
        assert!(!area.holds([5, 0]));
        // Past its bounds, none.
        assert!(!area.holds([-1, 5]));
        assert!(!area.holds([5, 21]));
    }
}
