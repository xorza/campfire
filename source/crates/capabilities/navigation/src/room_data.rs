use campfire_math::Num;
use serde::Deserialize;

/// The mode's `[navigation] room`: the least diameter of a walker whose room is each width of
/// whole cells from two, rising.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomData {
    pub cells: Vec<Num>,
}
