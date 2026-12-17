use campfire_common::DeclaredName;
use campfire_values::TextId;
use serde::{Deserialize, Serialize};

/// Where a player writes a line of chat (08-sessions.md, Chat): a layout, shown on the window's
/// bottom as the control bar stands while the player writes; its entry field, which takes the
/// line; its text window, which shows whom the line is to; and that window's text for each,
/// everyone and the player's allies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatEntry {
    pub layout: DeclaredName,
    pub entry: DeclaredName,
    pub label: DeclaredName,
    pub everyone: TextId,
    pub allies: TextId,
}
