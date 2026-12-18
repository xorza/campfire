use std::num::NonZeroU8;

use campfire_client_files::{ChatEntry, LayoutFile, MessageLines};
use campfire_common::DeclaredName;
use campfire_values::TextId;

use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::game_frames;
use crate::zero_hour::format::ini::in_game_ui_ini::InGameUiIni;
use crate::zero_hour::rules::archive_layout::ArchiveLayout;
use crate::zero_hour::stages::layout_import::{self, LayoutImport};

/// The chat (08-sessions.md, Chat): the layout of `InGameChat.wnd`, by its name, and the HUD's
/// entry, which names it, its entry field, its label of whom a line is to and the label's texts,
/// `Chat:Everyone` and `Chat:Allies`, as `SetInGameChatType` sets them.
#[derive(Debug)]
pub(crate) struct ChatImport {
    pub(crate) name: DeclaredName,
    pub(crate) layout: LayoutFile,
    pub(crate) entry: ChatEntry,
}

/// The messages `InGameUI` keeps, `MAX_UI_MESSAGES`.
const MOST_MESSAGES: NonZeroU8 = NonZeroU8::new(6).expect("6 is not 0");

/// The alpha a message starts its fade from, its color's whole 255.
const WHOLE_ALPHA: i32 = 255;

impl ChatImport {
    /// The chat of `layout`: its label blank, as the game writes it at each open, and its clear
    /// button hidden, which the client does not take; an error for a window it lacks.
    pub(crate) fn convert<F: Fn(&str) -> Option<ArchivePath>>(
        layout: &ArchiveLayout,
        import: &mut LayoutImport<'_, F>,
    ) -> Result<Self, ZeroHourError> {
        let mut layout = layout.clone();
        layout.own_window("StaticTextChatType")?.label = None;
        layout.own_window("ButtonClear")?.status.hidden = true;
        let own = |own: &str| -> Result<DeclaredName, ZeroHourError> {
            layout.own_place(own)?;
            Ok(layout_import::window_name(own).expect("a chat's window is named"))
        };
        let text = |id: &str| TextId::new(id).expect("a chat's text id is of letters and `-`");
        let entry = ChatEntry {
            layout: layout_import::window_name("InGameChat").expect("the chat's layout is named"),
            entry: own("TextEntryChat")?,
            label: own("StaticTextChatType")?,
            everyone: import.row_text(text("chat-everyone"), "Chat:Everyone"),
            allies: import.row_text(text("chat-allies"), "Chat:Allies"),
        };
        Ok(Self {
            name: entry.layout.clone(),
            layout: import.layout(&layout)?,
            entry,
        })
    }

    /// The HUD's lines of `ui`: at its message position, its points, the game's most, each whole
    /// for its delay, read in milliseconds as its name says (09-zero-hour.md, The messages show
    /// as long as their data says), then fading over the frames `InGameUI::update` takes to
    /// lower its alpha to none, each frame by a hundredth of its age in frames, as of the age at
    /// the delay's end.
    pub(crate) fn messages(ui: &InGameUiIni) -> MessageLines {
        #[expect(
            clippy::cast_sign_loss,
            reason = "the ceiling of a delay of no sign is not below 0"
        )]
        let timeout = (ui.message_delay_ms as f32 * game_frames::PER_MS).ceil() as u32;
        let (mut alpha, mut frames) = (WHOLE_ALPHA, 0_u32);
        // Each frame from the 100th of its age lowers the alpha by 1 at the least, so the alpha
        // is gone within 100 and 255 frames.
        for age in timeout + 1..=timeout + 100 + 255 {
            // `REAL_TO_INT` truncates the age's hundredth.
            let amount = (age as f32 * 0.01) as i32;
            alpha = (alpha - amount).max(0);
            frames += 1;
            if alpha == 0 {
                break;
            }
        }
        assert_eq!(
            alpha, 0,
            "a message's alpha is gone within its bound of frames"
        );
        MessageLines {
            at: ui.message_at,
            points: ui.message_points,
            most: MOST_MESSAGES,
            life_ms: ui.message_delay_ms,
            fade_ms: (frames * 1000 + 15) / 30,
        }
    }
}

#[cfg(test)]
mod tests;
