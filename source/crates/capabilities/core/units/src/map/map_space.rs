use campfire_geometry::Metric;
use campfire_math::{Num, Vec3};

use crate::map::ground::Ground;
use crate::map::height_grid::HeightGrid;
use crate::map::lowered_sample::LoweredSample;

/// A map's space: a plane over its ground, whose heights the sim reads, or 3D space, where a
/// position is its own point and the sim reads no ground, so a spatial map holds none
/// (04-capabilities/00-overview.md, A spatial map has no sim ground).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapSpace {
    Planar(Ground),
    Spatial,
}

impl MapSpace {
    /// The measure of distance of its maps.
    pub const fn metric(&self) -> Metric {
        match self {
            Self::Planar(_) => Metric::Planar,
            Self::Spatial => Metric::Spatial,
        }
    }

    /// The height grid of its ground; none on a flat ground or in 3D space.
    pub const fn grid(&self) -> Option<&HeightGrid> {
        match self {
            Self::Planar(ground) => ground.grid(),
            Self::Spatial => None,
        }
    }

    /// The space with `lowered`'s samples of its grid at their heights, as the match lowered
    /// them, from those of the map.
    pub(crate) fn lowered(&self, lowered: &[LoweredSample]) -> Self {
        match self {
            Self::Planar(ground) => Self::Planar(ground.lowered(lowered)),
            Self::Spatial => {
                debug_assert!(lowered.is_empty(), "3D space has no sample to lower");
                Self::Spatial
            }
        }
    }

    /// The point in space of the position `position`: on a planar map, its ground's height at it
    /// raised by the position's height above the ground (04-capabilities/00-overview.md, The sim's
    /// ground is the map's height grid); on a spatial map, the position itself.
    pub fn point(&self, position: Vec3) -> Vec3 {
        match self {
            Self::Planar(ground) => Vec3::new(
                position.x,
                ground.height(position.x, position.z) + position.y,
                position.z,
            ),
            Self::Spatial => position,
        }
    }

    /// The position of the point in space `point`, as `point` gives it back.
    pub fn position(&self, point: Vec3) -> Vec3 {
        match self {
            Self::Planar(ground) => {
                let height = ground.height(point.x, point.z);
                Vec3::new(point.x, point.y - height, point.z)
            }
            Self::Spatial => point,
        }
    }

    /// The highest of the ground's coarse cells the line from `a` to `b` crosses on the ground
    /// plane, as `Ground::highest_along` finds it; none on a spatial map, which has no ground.
    pub fn highest_along(&self, a: Vec3, b: Vec3) -> Option<Num> {
        match self {
            Self::Planar(ground) => ground.highest_along([a.x, a.z], [b.x, b.z]),
            Self::Spatial => None,
        }
    }

    /// Whether the line in space from `from` to `to` clears the ground by `slack`, as
    /// `Ground::clear_line` tests it; always on a spatial map, which has no ground.
    pub fn clear_line(&self, from: Vec3, to: Vec3, slack: Num) -> bool {
        match self {
            Self::Planar(ground) => ground.clear_line(from, to, slack),
            Self::Spatial => true,
        }
    }
}

impl Default for MapSpace {
    fn default() -> Self {
        Self::Planar(Ground::default())
    }
}

/// The space of `metric` on a flat ground, as a map with no height grid has.
impl From<Metric> for MapSpace {
    fn from(metric: Metric) -> Self {
        match metric {
            Metric::Planar => Self::default(),
            Metric::Spatial => Self::Spatial,
        }
    }
}
