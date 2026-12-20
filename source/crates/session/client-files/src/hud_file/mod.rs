use campfire_values::PackagePath;
use serde::{Deserialize, Serialize};

use crate::client_file::{ClientFile, ClientFormat};
use crate::client_path;
use crate::hud_file::caption_look::CaptionLook;
use crate::hud_file::chat_entry::ChatEntry;
use crate::hud_file::control_bar::ControlBar;
use crate::hud_file::diplomacy_screen::DiplomacyScreen;
use crate::hud_file::message_lines::MessageLines;
use crate::hud_file::minimap::Minimap;
use crate::hud_file::panel_grid::PanelGrid;
use crate::hud_file::power_bar::PowerBar;
use crate::hud_file::promotion_mark::PromotionMark;
use crate::hud_file::selection_flash::SelectionFlash;
use crate::hud_file::tag_mark::{MarkTint, TagMark};
use crate::panel_icon::PanelIcon;
use crate::radius_decal::RadiusDecal;

/// A mode's `client/hud.toml`: which units show their bars, how a hit shows, the command panel's
/// grid, how a button shows the progress of its work, the minimap, the icon each level from 2
/// shows beside its unit's bars, the power bar, the marks of tags, the flash of a unit selected, the idle workers' button, and
/// the control bar its parts show in, the lines of its messages, its captions, where a player writes a line of
/// chat, the diplomacy screen, what shows over a unit as its level rises, and the decal of the
/// radius a guard's aim shows; a mode of no file, or
/// a field the file does not give, shows every unit's bars, a ring for each hit, the default grid,
/// a bar of progress, the default minimap, no level, no power bar, no flash, no button and no control bar,
/// each part in its corner, no message, no caption, no chat, no diplomacy screen, nothing over a unit that
/// rises and no guard's radius (02-engine-core.md, Bars in screen space;
/// 02-engine-core.md, The mode chooses its hit mark; 02-engine-core.md, A look places its buttons;
/// 02-engine-core.md, A level shows its icon; 02-engine-core.md, The panel shows the power bar;
/// 02-engine-core.md, A button's clock shows what remains; 02-engine-core.md, The control bar is a
/// layout; 08-sessions.md, Chat; 02-engine-core.md, The diplomacy screen; 02-engine-core.md, A
/// level's rise shows over its unit; 02-engine-core.md, An aimed action shows its radius).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HudFile {
    pub bars: ShownBars,
    pub hit_mark: HitMark,
    pub panel: PanelGrid,
    #[serde(skip_serializing_if = "ButtonProgress::is_bar")]
    pub progress: ButtonProgress,
    pub minimap: Minimap,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub level_icons: Vec<PanelIcon>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power_bar: Option<PowerBar>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tag_marks: Vec<TagMark>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selection_flash: Option<SelectionFlash>,
    #[serde(skip_serializing_if = "IdleWorkers::is_hidden")]
    pub idle_workers: IdleWorkers,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub control_bar: Option<ControlBar>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub messages: Option<MessageLines>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub captions: Option<CaptionLook>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat: Option<ChatEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diplomacy: Option<DiplomacyScreen>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub promotion: Option<PromotionMark>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guard_cursor: Option<RadiusDecal>,
}

impl HudFile {
    /// The tints a model may take of the file: each tag mark's, by its place, then the selection
    /// flash's.
    pub fn tints(&self) -> impl Iterator<Item = MarkTint> + '_ {
        let marks = self.tag_marks.iter().map(|mark| mark.tint);
        marks.chain(self.selection_flash.map(|flash| flash.tint))
    }

    /// The icon a unit at `level` shows; none at level 1 and past the last icon.
    pub fn level_icon(&self, level: u32) -> Option<&PanelIcon> {
        let at = usize::try_from(level).ok()?.checked_sub(2)?;
        self.level_icons.get(at)
    }
}

/// Which units show their bars: all of them, as a MOBA shows them; or those the player selected
/// and the one under the cursor, as Zero Hour's `Drawable::drawHealthBar` shows them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShownBars {
    #[default]
    All,
    Selected,
}

/// Whether the HUD shows the button of the player's idle workers, which shows their count, dimmed
/// at none, and selects the next as the idle worker key does, as StarCraft II's counts them
/// (02-engine-core.md, The idle worker key and button take the next idle worker).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdleWorkers {
    #[default]
    Hidden,
    Counted,
}

impl IdleWorkers {
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `skip_serializing_if` passes the field by reference"
    )]
    const fn is_hidden(&self) -> bool {
        matches!(self, Self::Hidden)
    }
}

/// How a button shows the progress of its work, as the queue's head's: a bar along its foot that
/// grows, as StarCraft II's command card shows it; or a clock that darkens the part of it the hand
/// from twelve o'clock has not swept, in its sRGB color and alpha, as Zero Hour's
/// `drawRemainingRectClock` darkens it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ButtonProgress {
    #[default]
    Bar,
    Clock([u8; 4]),
}

impl ButtonProgress {
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `skip_serializing_if` passes the field by reference"
    )]
    const fn is_bar(&self) -> bool {
        matches!(self, Self::Bar)
    }
}

/// What a unit shows as its life drops: a ring on the ground round it, as a MOBA's HUD marks a
/// hit; or nothing, as Zero Hour marks none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HitMark {
    #[default]
    Ring,
    Hidden,
}

impl HudFile {
    /// Where a mode's package holds it.
    pub fn path() -> PackagePath {
        client_path::parse("client/hud.toml")
    }
}

impl ClientFile for HudFile {
    const FORMAT: ClientFormat = ClientFormat::Toml;
}

pub(crate) mod attack_mark;
pub(crate) mod beacon_pulse;
pub(crate) mod caption_look;
pub(crate) mod chat_entry;
pub(crate) mod control_bar;
pub(crate) mod diplomacy_screen;
pub(crate) mod message_lines;
pub(crate) mod minimap;
pub(crate) mod panel_grid;
pub(crate) mod power_bar;
pub(crate) mod promotion_mark;
pub(crate) mod radar_mark;
pub(crate) mod selection_flash;
pub(crate) mod tag_icon;
pub(crate) mod tag_mark;

#[cfg(test)]
mod tests;
