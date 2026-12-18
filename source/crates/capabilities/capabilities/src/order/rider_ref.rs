use campfire_sim::StableId;
use serde::{Deserialize, Serialize};

/// A rider an exit of a bot's script lets out: the unit of the stable id `unit.id` gave the think
/// (04-capabilities/control.md, A rider is named by its id).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RiderRef {
    pub id: StableId,
}
