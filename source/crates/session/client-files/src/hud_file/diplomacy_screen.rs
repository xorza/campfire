use std::collections::BTreeMap;

use campfire_common::DeclaredName;
use campfire_values::TextId;
use serde::{Deserialize, Serialize};

/// The diplomacy screen (02-engine-core.md, The diplomacy screen): a layout, hidden until the keys
/// file's chord or the control bar's button shows it, and hidden again by either or its button
/// that closes it; its rows, from the first, one for each player in the order of their player
/// slots; the text of each value of a choice its rows show as their players' sides, a row of a
/// value of no text showing none; and the state of a player in play and out of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiplomacyScreen {
    pub layout: DeclaredName,
    pub close: DeclaredName,
    pub rows: Vec<DiplomacyRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sides: Option<PickTexts>,
    pub playing: StateText,
    pub out: StateText,
}

/// A row's text windows of the diplomacy screen: its player's name, its side, its team and its
/// state, each in its player's color but the state, in the state's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiplomacyRow {
    pub player: DeclaredName,
    pub side: DeclaredName,
    pub team: DeclaredName,
    pub state: DeclaredName,
}

/// The text of each value of the choice `choice`, by the value's name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PickTexts {
    pub choice: DeclaredName,
    pub texts: BTreeMap<DeclaredName, TextId>,
}

/// How a player's state shows: its text, in its sRGB color.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateText {
    pub text: TextId,
    pub color: [u8; 3],
}
