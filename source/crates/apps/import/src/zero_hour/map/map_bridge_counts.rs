use serde::{Deserialize, Serialize};

/// The bridges a map's import lays: the decks its drawn bridges lay, and the towers its landmark
/// bridges stand on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapBridgeCounts {
    pub decks: usize,
    pub towers: usize,
}
