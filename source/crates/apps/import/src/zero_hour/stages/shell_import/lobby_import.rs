use campfire_client_files::{LayoutFile, LobbyMenu, LobbyMenuFields};
use campfire_common::DeclaredName;

use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::wnd::wnd_file::WndKind;
use crate::zero_hour::rules::shell_layouts::ShellLayouts;
use crate::zero_hour::stages::layout_import::{self, LayoutImport};

/// The lobby and its layout, the game's LAN lobby (09-zero-hour.md, Zero Hour's lobby is its LAN lobby).
#[derive(Debug)]
pub(super) struct LobbyImport {
    pub(super) name: DeclaredName,
    pub(super) layout: LayoutFile,
    pub(super) menu: LobbyMenu,
}

/// The list of games, which lists the sessions; the lobby's other lists, its entries and its
/// buttons but join and back do what the engine does not yet hold.
const SESSIONS: &str = "ListboxGames";

impl LobbyImport {
    /// The lobby of `layouts`: its list of games, its join and its back bound, every other widget
    /// but a button disabled, as the shell disables each button it binds to nothing.
    pub(super) fn convert<F: Fn(&str) -> Option<ArchivePath>>(
        layouts: &ShellLayouts,
        import: &mut LayoutImport<'_, F>,
    ) -> Result<Self, ZeroHourError> {
        let mut lobby = layouts.lobby.clone();
        let mut named = |own: &str| -> Result<DeclaredName, ZeroHourError> {
            lobby.own_window(own)?;
            Ok(layout_import::window_name(own).expect("a lobby's window is named"))
        };
        let [sessions, join, back] = [named(SESSIONS)?, named("ButtonJoin")?, named("ButtonBack")?];
        for window in &mut lobby.file.windows {
            let own = window.name.rsplit_once(':').map(|(_, own)| own);
            let binds = own.is_some_and(|own| own.eq_ignore_ascii_case(SESSIONS));
            let widget = !matches!(
                window.kind,
                WndKind::User | WndKind::PushButton | WndKind::StaticText
            );
            if widget && !binds {
                window.status.enabled = false;
            }
        }
        let layout = import.layout(&lobby)?;
        let name = DeclaredName::new("lan_lobby").expect("a layout's name is a name");
        let menu = LobbyMenu::new(LobbyMenuFields {
            layout: name.clone(),
            sessions,
            join,
            back,
        })?;
        Ok(Self { name, layout, menu })
    }
}
