use campfire_common::DeclaredName;
use serde::{Deserialize, Serialize};

/// A playing team as a mode's manifest declares it: its name, how many player slots it holds of
/// players its host gives no team, and the most players a host's picks may put on it, its
/// `player_slots` when it names none (04-capabilities/games.md, A team holds at most its most).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TeamManifest {
    pub name: DeclaredName,
    pub player_slots: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub most: Option<u32>,
}

impl TeamManifest {
    /// The most players it holds.
    pub fn most(&self) -> u32 {
        self.most.unwrap_or(self.player_slots)
    }
}
