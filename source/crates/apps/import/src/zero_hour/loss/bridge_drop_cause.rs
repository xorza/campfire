use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why a map's drawn bridge, a pair of its bridge ends, lays no deck, and but for `Overlaps`
/// draws nothing (09-zero-hour.md, A drawn bridge is a map's deck and a map's model;
/// 04-capabilities/navigation.md, One deck layer).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum BridgeDropCause {
    /// No bridge of `Roads.ini` is of its template's name, as the game then lays none.
    NoTemplate,
    /// No file holds its template's model or the model's left section, as the game then lays
    /// none.
    NoModel,
    /// Its ends meet on the ground plane, lie past the world's bound, or its model's sides are no
    /// width apart, which lays no deck.
    NoDeck,
    /// Its deck overlaps an earlier bridge's, as no two decks of the one deck layer may: it draws
    /// as the game draws it, beside the earlier bridge.
    Overlaps,
}
