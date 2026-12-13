use campfire_math::Distance;
use campfire_values::TagFilterData;
use serde::{Deserialize, Serialize};

/// A unit type's `vision.shown`: every other group sees the cells within `range` of its unit, as
/// the grid's sight looks, while its tags pass `requires`, all of them when absent
/// (04-capabilities/vision.md, A type may show itself).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShownRangeData {
    pub range: Distance,
    #[serde(default)]
    pub requires: TagFilterData,
}
