use campfire_actions::UnitCommand;
use campfire_common::DeclaredName;
use serde::Serialize;

/// A button of `CommandButton.ini` a script takes from the panel of a template's units, or adds at
/// a place there, from 1.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ScriptButton {
    pub(crate) object: String,
    pub(crate) button: String,
    pub(crate) place: Option<u8>,
}

/// What a script's button orders, of each unit type whose panel is its template's, none for a
/// button the package makes nothing of; and, for one it adds, what the button at its place does
/// (campaign.md, A removed button bars what it orders).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct ButtonOrders {
    pub(crate) orders: Vec<NamedOrder>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) replaced: Vec<NamedOrder>,
}

/// An order a button gives a unit of a type, and whether a bot that loses the button gives it no
/// more.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct NamedOrder {
    pub(crate) unit_type: DeclaredName,
    #[serde(flatten)]
    pub(crate) gives: ButtonGives,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) bots: bool,
}

/// What a button gives: an action, or a command of none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub(crate) enum ButtonGives {
    Action { action: DeclaredName },
    Command { command: UnitCommand },
}
