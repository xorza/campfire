use campfire_common::DeclaredName;
use campfire_math::Num;
use serde::Deserialize;

/// The mode's deck layer, `[navigation] deck`: the layer every deck lies on, the layer whose
/// walkers walk the decks, and the height in meters under which a deck walls the ground of that
/// layer below it (04-capabilities/navigation.md, A deck is a layer over its base).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckLayerData {
    pub layer: DeclaredName,
    pub over: DeclaredName,
    pub clearance: Num,
}
