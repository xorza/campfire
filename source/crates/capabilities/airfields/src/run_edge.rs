use campfire_geometry::Bounds;
use campfire_math::Num;
use serde::{Deserialize, Serialize};

/// Where on the play area's edge a run's aircraft enter: the side nearest the acting unit, or the
/// corner farthest from the run's target, as Zero Hour's `OCLSpecialPower` creates a list at
/// `CREATE_AT_EDGE_NEAR_SOURCE` or `CREATE_AT_EDGE_FARTHEST_FROM_TARGET`
/// (04-capabilities/airfields.md, A run enters at the play area's edge nearest its source;
/// 04-capabilities/airfields.md, A run may enter at the corner farthest from its target).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunEdge {
    #[default]
    NearSource,
    FarFromTarget,
}

impl RunEdge {
    /// Its point of `play` on the ground plane, for a run from `source` toward `target`.
    pub(crate) fn point(self, play: Bounds, source: [Num; 2], target: [Num; 2]) -> [Num; 2] {
        match self {
            Self::NearSource => play.nearest_side(source),
            Self::FarFromTarget => play.farthest_corner(target),
        }
    }
}
