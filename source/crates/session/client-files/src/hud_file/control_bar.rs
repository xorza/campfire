use std::collections::BTreeMap;

use campfire_common::DeclaredName;
use campfire_values::TextId;
use serde::{Deserialize, Serialize};

/// The control bar: a layout the client draws along the window's bottom, each player's that of its
/// pick of a choice, as Zero Hour's takes its scheme by its player's side, the windows of each of
/// its layouts the HUD draws its parts in, which the client binds as it loads, the texts of its
/// lines, and the powers' shortcut bar of each value of the choice that has one, by the value's
/// name (02-engine-core.md, The control bar is a layout; 02-engine-core.md, The powers' shortcut
/// bar).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlBar {
    pub choice: DeclaredName,
    /// The layout of each value of the choice, by the value's name.
    pub layouts: BTreeMap<DeclaredName, DeclaredName>,
    /// The layout of a player of no pick `layouts` names, as an observer.
    pub unpicked: DeclaredName,
    pub windows: BarWindows,
    pub texts: BarTexts,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shortcuts: BTreeMap<DeclaredName, ShortcutBar>,
}

/// The mode's texts of a control bar's lines: the player's amounts, of each resource's amount by
/// the resource's name, and a site's progress, of its whole percent, `PERCENT`
/// (03-game-scripting.md, A text takes its arguments by name).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BarTexts {
    pub funds: TextId,
    pub site: TextId,
}

impl BarTexts {
    /// The name of a site's text's argument.
    pub const PERCENT: &str = "percent";
}

/// A powers' shortcut bar: its layout, which the client draws on the window's right edge; its
/// window that holds the rest, which shows while its player's units hold one of its actions; its
/// buttons' windows, from the first it fills; and its actions, in the order it fills its buttons
/// with those its player's units hold, as Zero Hour's `populateSpecialPowerShortcut` fills them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShortcutBar {
    pub layout: DeclaredName,
    pub root: DeclaredName,
    pub buttons: Vec<ShortcutButton>,
    pub actions: Vec<DeclaredName>,
}

/// A button's windows of a shortcut bar: the button, and its frame, which shows and hides with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShortcutButton {
    pub button: DeclaredName,
    pub frame: DeclaredName,
}

/// The windows of a control bar's layouts the HUD draws in: the panel's, which shows while it
/// shows a unit's buttons; that of each place of its grid, in the order of its places; that of
/// each entry of a queue, from its head; the site's, which shows while it shows a site, with its
/// text and its button that cancels it; the text of the player's amounts; the minimap's; the power
/// bar's; and the buttons of the idle workers, of the perks, of the beacon's placing and of the
/// diplomacy screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BarWindows {
    pub panel: DeclaredName,
    pub places: Vec<DeclaredName>,
    pub queue: Vec<DeclaredName>,
    pub site: DeclaredName,
    pub site_text: DeclaredName,
    pub site_cancel: DeclaredName,
    pub funds: DeclaredName,
    pub minimap: DeclaredName,
    pub power_bar: DeclaredName,
    pub idle_workers: DeclaredName,
    pub perks: DeclaredName,
    pub beacon: DeclaredName,
    pub diplomacy: DeclaredName,
}
