use campfire_values::{PackagePath, TagFilterData};
use serde::{Deserialize, Serialize};

use crate::client_file::{ClientFile, ClientFormat};
use crate::client_path;

/// A mode's `client/selecting.toml`: the filters of the match's tags that name what the selection's
/// keys take of the player's units, the army, the aircraft, the workers and the heroes, and the
/// tiers of its bases, of which the base's view takes the first that holds a unit; a key whose
/// filter the file leaves out does nothing (selection-and-camera.md, The mode names what each key
/// takes).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SelectingFile {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub army: Option<TagFilterData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aircraft: Option<TagFilterData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workers: Option<TagFilterData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heroes: Option<TagFilterData>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bases: Vec<TagFilterData>,
}

impl SelectingFile {
    /// Where a mode's package holds it.
    pub fn path() -> PackagePath {
        client_path::parse("client/selecting.toml")
    }
}

impl ClientFile for SelectingFile {
    const FORMAT: ClientFormat = ClientFormat::Toml;
}

#[cfg(test)]
mod tests;
