use campfire_client_files::{DiplomacyRow, DiplomacyScreen, LayoutFile, PickTexts, StateText};
use campfire_common::DeclaredName;
use campfire_values::TextId;

use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::rules::archive_layout::ArchiveLayout;
use crate::zero_hour::stages::layout_import::{self, LayoutImport};
use crate::zero_hour::stages::shell_import::setup_import::SetupImport;
use crate::zero_hour::stages::skirmish_start::SkirmishStart;

/// The diplomacy screen (02-engine-core.md, The diplomacy screen): the layout of `Diplomacy.wnd`,
/// by its name, and the HUD's screen, which names it, its button `ButtonHide`, the windows of its
/// rows, `StaticTextPlayer`, `StaticTextSide`, `StaticTextTeam` and `StaticTextStatus` of each
/// number from 0, its factions' texts and its states', `GUI:PlayerAlive` in green and
/// `GUI:PlayerDead` in red, as `PopulateInGameDiplomacyPopup` writes them.
#[derive(Debug)]
pub(crate) struct DiplomacyImport {
    pub(crate) name: DeclaredName,
    pub(crate) layout: LayoutFile,
    pub(crate) screen: DiplomacyScreen,
}

/// The rows `Diplomacy.wnd` may hold, one of each of the game's `MAX_SLOTS`.
const MOST_ROWS: usize = 8;

/// The colors `PopulateInGameDiplomacyPopup` writes a player's state in, alive and dead.
const ALIVE: [u8; 3] = [0, 255, 0];
const DEAD: [u8; 3] = [255, 0, 0];

impl DiplomacyImport {
    /// The screen of `layout`, its sides the texts of `start`'s factions as the setup shows them:
    /// a row of each number whose player's window it holds, its texts blank, as the game writes
    /// them as it shows; its mute buttons and their title hidden, as the client mutes no player,
    /// and its tabs of the buddies, which the game shows to a player of an online profile alone;
    /// an error for a window of a row, its close button or its tabs it lacks.
    pub(crate) fn convert<F: Fn(&str) -> Option<ArchivePath>>(
        layout: &ArchiveLayout,
        start: &SkirmishStart,
        import: &mut LayoutImport<'_, F>,
    ) -> Result<Self, ZeroHourError> {
        let mut layout = layout.clone();
        let rows = (0..MOST_ROWS)
            .take_while(|row| layout.own_place(&format!("StaticTextPlayer{row}")).is_ok())
            .count();
        for own in [
            "StaticTextMuteTitle",
            "RadioButtonInGame",
            "RadioButtonBuddies",
        ] {
            layout.own_window(own)?.status.hidden = true;
        }
        let mut screen_rows = Vec::with_capacity(rows);
        for row in 0..rows {
            for mute in ["ButtonMute", "ButtonUnMute"] {
                if let Ok(button) = layout.own_window(&format!("{mute}{row}")) {
                    button.status.hidden = true;
                }
            }
            let mut text = |column: &str| -> Result<DeclaredName, ZeroHourError> {
                let own = format!("StaticText{column}{row}");
                layout.own_window(&own)?.label = None;
                Ok(layout_import::window_name(&own).expect("a row's window is named"))
            };
            screen_rows.push(DiplomacyRow {
                player: text("Player")?,
                side: text("Side")?,
                team: text("Team")?,
                state: text("Status")?,
            });
        }
        layout.own_place("ButtonHide")?;
        let factions = SetupImport::factions(start, import);
        let sides = PickTexts {
            choice: factions.choice,
            texts: (factions.values.into_iter())
                .map(|row| (row.name, row.text))
                .collect(),
        };
        let mut state = |id: &str, label: &str, color| StateText {
            text: import.row_text(
                TextId::new(id).expect("a state's text id is of letters and `-`"),
                label,
            ),
            color,
        };
        let screen = DiplomacyScreen {
            layout: layout_import::window_name("Diplomacy").expect("the screen's layout is named"),
            close: layout_import::window_name("ButtonHide").expect("the close button is named"),
            rows: screen_rows,
            sides: Some(sides),
            playing: state("diplomacy-alive", "GUI:PlayerAlive", ALIVE),
            out: state("diplomacy-dead", "GUI:PlayerDead", DEAD),
        };
        Ok(Self {
            name: screen.layout.clone(),
            layout: import.layout(&layout)?,
            screen,
        })
    }
}

#[cfg(test)]
mod tests;
