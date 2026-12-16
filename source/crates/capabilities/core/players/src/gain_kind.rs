use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Where a gain of a player's resources comes from, which the resources total apart, so a mode's
/// tally counts the kinds its game counts as earned (04-capabilities/games.md, A gain names its kind).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, EnumAll,
)]
#[serde(rename_all = "snake_case")]
pub enum GainKind {
    /// A worker's load, delivered.
    Delivery,
    /// A unit's income over time.
    Income,
    /// A channel's pay.
    Channel,
    /// A kill's bounty.
    Bounty,
    /// What a theft takes from another player.
    Theft,
    /// An action's effect that adds a resource.
    Effect,
    /// A script's add.
    Script,
    /// What a cancel, a sale or a refund gives back.
    Refund,
}

impl GainKind {
    /// Its place among the kinds.
    pub const fn index(self) -> usize {
        self as usize
    }
}
