use std::collections::BTreeMap;

use campfire_common::DeclaredName;
use serde::{Deserialize, Serialize};

/// The control bar: a layout the client draws along the window's bottom, each player's that of
/// its pick of a choice, as Zero Hour's takes its scheme by its player's side, and the windows of
/// each of its layouts the HUD draws its parts in, which the client binds as it loads
/// (control-bar.md, The control bar is a layout).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlBar {
    pub choice: DeclaredName,
    /// The layout of each value of the choice, by the value's name.
    pub layouts: BTreeMap<DeclaredName, DeclaredName>,
    /// The layout of a player of no pick `layouts` names, as an observer.
    pub unpicked: DeclaredName,
    pub windows: BarWindows,
}

/// The windows of a control bar's layouts the HUD draws in: the panel's, which shows while it
/// shows a unit's buttons; that of each place of its grid, in the order of its places; that of
/// each entry of a queue, from its head; the site's, which shows while it shows a site, with its
/// text and its button that cancels it; the text of the player's amounts; the minimap's; the power
/// bar's; and the buttons of the idle workers and of the perks.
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
}
