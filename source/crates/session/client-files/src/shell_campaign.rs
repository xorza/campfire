use campfire_common::{DeclaredName, MapName};
use serde::{Deserialize, Serialize};

/// A campaign of the shell: its name, which its buttons pick it by, and the maps of its missions,
/// in the order a victory moves through them, the first played first (campaign.md, A campaign is
/// the shell's list of missions).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShellCampaign {
    pub name: DeclaredName,
    pub missions: Vec<MapName>,
}
