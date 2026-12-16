use campfire_math::Num;
use campfire_units::MapPoint;
use serde::{Deserialize, Serialize};

/// A deck of the map, `[[navigation.decks]]`: from the point `from` of the ground plane to `to`,
/// `width` meters wide about the line between them, and at the height `heights` gives at each
/// end, as the map's ground measures heights, on the mode's deck layer for the whole match
/// (04-capabilities/navigation.md, Two kinds of deck).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckData {
    pub from: MapPoint,
    pub to: MapPoint,
    pub width: Num,
    pub heights: [Num; 2],
}
