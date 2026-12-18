use campfire_math::{Num, Rounding, Vec3};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::polygon::Polygon;
use crate::shape::Shape;

/// A map's bounds: the closed rectangle from `min` to `max` on the ground plane, each `[x, z]`.
/// No unit is ever outside them. A map's `[bounds]` writes them as `min` and `max`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Bounds {
    min: [Num; 2],
    max: [Num; 2],
}

impl Bounds {
    /// The whole world, within `Vec3::BOUND`: the bounds of a match without a map.
    pub const WORLD: Self = Self {
        min: [Num::from_bits(-Vec3::BOUND.to_bits()); 2],
        max: [Vec3::BOUND; 2],
    };

    /// The bounds from `min` to `max`; `None` unless `min` is below `max` on both axes and both
    /// are within the world's bound.
    pub const fn new(min: [Num; 2], max: [Num; 2]) -> Option<Self> {
        let bound = Vec3::BOUND.to_bits();
        let mut axis = 0;
        while axis < 2 {
            let (low, high) = (min[axis].to_bits(), max[axis].to_bits());
            if low >= high || low < -bound || high > bound {
                return None;
            }
            axis += 1;
        }
        Some(Self { min, max })
    }

    /// The bounds of `polygon`: the least and the most `x` and `z` of its points.
    pub fn of(polygon: &Polygon) -> Self {
        let points = polygon.points();
        let mut min = points[0];
        let mut max = min;
        for point in points {
            for axis in 0..2 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        // A simple polygon spans both axes, as three points on one line overlap two edges.
        Self::new(min, max).expect("a polygon spans both axes within the world's bound")
    }

    pub const fn min(self) -> [Num; 2] {
        self.min
    }

    pub const fn max(self) -> [Num; 2] {
        self.max
    }

    /// Whether `position` is within the bounds on the ground plane, edges included, and within the
    /// world's bound in height, as every place is.
    pub const fn contains(self, position: Vec3) -> bool {
        self.min[0].to_bits() <= position.x.to_bits()
            && position.x.to_bits() <= self.max[0].to_bits()
            && self.min[1].to_bits() <= position.z.to_bits()
            && position.z.to_bits() <= self.max[1].to_bits()
            && position.y.to_bits().unsigned_abs() <= Vec3::BOUND.to_bits().unsigned_abs()
    }

    /// Whether `shape` at `position` lies within the bounds on the ground plane, its edges on
    /// theirs among them.
    pub fn holds(self, position: Vec3, shape: &Shape) -> bool {
        let extent = shape.extent();
        let ground = [position.x, position.z];
        (0..2).all(|axis| {
            ground[axis]
                .checked_sub(extent[axis])
                .is_some_and(|low| low >= self.min[axis])
                && ground[axis]
                    .checked_add(extent[axis])
                    .is_some_and(|high| high <= self.max[axis])
        })
    }

    /// How far a straight path from `from` along the unit vector `direction` stays within the
    /// bounds on the ground plane, and within the world's bound in height: 0 from a point
    /// outside. Each axis's distance rounds toward the start, so the path that far reaches no
    /// edge's far side. An axis the path barely moves along cannot be the one it leaves by, so a
    /// ratio too large to hold is never the nearest.
    pub fn exit(self, from: Vec3, direction: Vec3) -> Num {
        if !self.contains(from) {
            return Num::ZERO;
        }
        let height = Vec3::BOUND;
        [
            (from.x, direction.x, self.min[0], self.max[0]),
            (from.y, direction.y, -height, height),
            (from.z, direction.z, self.min[1], self.max[1]),
        ]
        .into_iter()
        .filter_map(|(at, moves, min, max)| {
            let edge = if moves > Num::ZERO { max } else { min };
            (edge - at).checked_div(moves, Rounding::Floor)
        })
        .min()
        .expect("a unit vector moves along an axis")
        .max(Num::ZERO)
    }

    /// How far a straight path from `[x, z]` along the unit vector `direction` on the ground plane
    /// goes before it enters the bounds: 0 from a point within them, else the farthest of the
    /// distances to the near edges it crosses, each rounded up, so the path that far stands past
    /// them; `None` for a path that never enters, as it runs beside them or away, or leaves an
    /// axis's span before it reaches another's, as the slab test finds.
    pub fn entry(self, [x, z]: [Num; 2], direction: [Num; 2]) -> Option<Num> {
        let mut enter = Num::ZERO;
        let mut leave = Num::MAX;
        for (at, moves, min, max) in [
            (x, direction[0], self.min[0], self.max[0]),
            (z, direction[1], self.min[1], self.max[1]),
        ] {
            let within = min <= at && at <= max;
            if moves == Num::ZERO {
                if !within {
                    return None;
                }
                continue;
            }
            let (near, far) = if moves > Num::ZERO {
                (min, max)
            } else {
                (max, min)
            };
            if !within {
                // A ratio too large to hold lies past any path, so the path never gets there.
                let to_near = (near - at).checked_div(moves, Rounding::Ceiling)?;
                if to_near < Num::ZERO {
                    return None;
                }
                enter = enter.max(to_near);
            }
            if let Some(to_far) = (far - at).checked_div(moves, Rounding::Floor) {
                leave = leave.min(to_far);
            }
        }
        (enter <= leave).then_some(enter)
    }

    /// Whether `inner` lies within these bounds, edges included.
    pub const fn encloses(self, inner: Self) -> bool {
        let mut axis = 0;
        while axis < 2 {
            let low = inner.min[axis].to_bits() >= self.min[axis].to_bits();
            let high = inner.max[axis].to_bits() <= self.max[axis].to_bits();
            if !(low && high) {
                return false;
            }
            axis += 1;
        }
        true
    }

    /// The point of the side nearest `[x, z]` by its one coordinate, that coordinate the side's
    /// and the other `[x, z]`'s, the first of the sides of most `z`, most `x`, least `z` and least
    /// `x` on a tie, as Zero Hour's `findClosestEdgePoint` takes the top, the right, the bottom
    /// and the left of its extent, its `y` the engine's `−z`.
    pub fn nearest_side(self, [x, z]: [Num; 2]) -> [Num; 2] {
        let sides = [
            ((z - self.max[1]).abs(), [x, self.max[1]]),
            ((x - self.max[0]).abs(), [self.max[0], z]),
            ((z - self.min[1]).abs(), [x, self.min[1]]),
            ((x - self.min[0]).abs(), [self.min[0], z]),
        ];
        let mut nearest = sides[0];
        for side in &sides[1..] {
            if side.0 < nearest.0 {
                nearest = *side;
            }
        }
        nearest.1
    }

    /// The corner farthest from `[x, z]` by each coordinate apart: the most `x` for a point of
    /// less `x` than the middle's, else the least, and the least `z` for one of more `z`, else the
    /// most, as Zero Hour's `findFarthestEdgePoint` takes its extent's high side for a point below
    /// its half, its `y` the engine's `−z`.
    pub fn farthest_corner(self, [x, z]: [Num; 2]) -> [Num; 2] {
        let x = if x + x < self.min[0] + self.max[0] {
            self.max[0]
        } else {
            self.min[0]
        };
        let z = if z + z > self.min[1] + self.max[1] {
            self.min[1]
        } else {
            self.max[1]
        };
        [x, z]
    }

    /// The point of the bounds nearest `[x, z]`.
    pub fn clamp_ground(self, [x, z]: [Num; 2]) -> [Num; 2] {
        [
            x.clamp(self.min[0], self.max[0]),
            z.clamp(self.min[1], self.max[1]),
        ]
    }

    /// The point of the bounds nearest `position` on the ground plane, at its height.
    pub fn clamp(self, position: Vec3) -> Vec3 {
        self.ground_point([position.x, position.z], position)
    }

    /// The point of the bounds nearest `[x, z]` on the ground plane, at the height of `position`: a
    /// unit ordered to a point on the ground keeps its height.
    pub fn ground_point(self, ground: [Num; 2], position: Vec3) -> Vec3 {
        let [x, z] = self.clamp_ground(ground);
        Vec3::new(x, position.y, z)
    }
}

/// A map's `[bounds]`: `min` and `max` as `[x, z]`, refused unless they make bounds.
impl<'de> Deserialize<'de> for Bounds {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            min: [Num; 2],
            max: [Num; 2],
        }
        let Fields { min, max } = Fields::deserialize(deserializer)?;
        Self::new(min, max).ok_or_else(|| {
            D::Error::custom("bounds need min below max, both within the world's bound")
        })
    }
}

#[cfg(test)]
mod tests;
