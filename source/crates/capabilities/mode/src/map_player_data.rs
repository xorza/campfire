use std::collections::BTreeMap;

use campfire_common::DeclaredName;
use serde::{Deserialize, Serialize};

/// A player a map declares, which a session on the map plays in the player slot of its place
/// among them: its name, as the map's own format names it, its team among the mode's, who plays
/// it, and its pick of each of the mode's choices it fixes (campaign.md, A map declares its
/// players).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapPlayerData {
    pub name: String,
    pub team: DeclaredName,
    #[serde(default, skip_serializing_if = "MapPlays::is_nobody")]
    pub plays: MapPlays,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub picks: BTreeMap<DeclaredName, DeclaredName>,
}

/// Who plays a map's player: a person, whom the host lets in, or no one, whose units only the
/// map's scripts order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MapPlays {
    Person,
    #[default]
    Nobody,
}

impl MapPlays {
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `skip_serializing_if` passes a reference"
    )]
    const fn is_nobody(&self) -> bool {
        matches!(self, Self::Nobody)
    }
}
