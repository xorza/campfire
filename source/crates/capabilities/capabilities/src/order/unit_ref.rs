use campfire_sim::StableId;
use campfire_values::FilterData;
use serde::{Deserialize, Serialize};

/// A unit an order of a bot's script names: the nearest that a filter selects, or the unit of the
/// stable id `unit.id` gave the think, which the order takes as it would the nearest
/// (04-capabilities/control.md, A bot's script names what it orders).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum UnitRef {
    Nearest(FilterData),
    Id { id: StableId },
}
