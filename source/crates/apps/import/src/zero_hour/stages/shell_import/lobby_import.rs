use campfire_client_files::{
    LayoutFile, LobbyChat, LobbyMenu, LobbyMenuFields, LobbyName, LobbySession,
};
use campfire_common::DeclaredName;

use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::rules::archive_layout::ArchiveLayout;
use crate::zero_hour::rules::shell_layouts::ShellLayouts;
use crate::zero_hour::stages::layout_import::{self, LayoutImport};

/// The lobby and its layout, the game's LAN lobby (09-zero-hour.md, Zero Hour's lobby is its LAN lobby).
#[derive(Debug)]
pub(super) struct LobbyImport {
    pub(super) name: DeclaredName,
    pub(super) layout: LayoutFile,
    pub(super) menu: LobbyMenu,
}

impl LobbyImport {
    /// The lobby of `layouts`: its list of games, its join, its back and its host bound, its Direct
    /// Connect left to draw disabled (09-zero-hour.md, Direct Connect stays disabled), its name's
    /// entry and clear, its list of players, and its chat's list, entry and emote, which the game
    /// reads as the chat's send, every widget of the game's lobby; and the game info's window
    /// placed over its own, hidden as the game creates it, its host's and its map's names and its
    /// players bound as what the lobby shows of the chosen session; the shell disables each button
    /// it binds to nothing.
    pub(super) fn convert<F: Fn(&str) -> Option<ArchivePath>>(
        layouts: &ShellLayouts,
        import: &mut LayoutImport<'_, F>,
    ) -> Result<Self, ZeroHourError> {
        let mut lobby = layouts.lobby.clone();
        let info = &layouts.game_info;
        let root = lobby.place("StaticTextGameInfo", &info.file)?;
        lobby.file.windows[root].status.hidden = true;
        let lobby = &lobby;
        let named_of = |layout: &ArchiveLayout, own: &str| -> Result<DeclaredName, ZeroHourError> {
            layout.own_place(own)?;
            Ok(layout_import::window_name(own).expect("a lobby's window is named"))
        };
        let named = |own: &str| named_of(lobby, own);
        let shown = |own: &str| named_of(info, own);
        let session = LobbySession {
            window: shown("ParentGameInfo")?,
            host: shown("StaticTextGameName")?,
            map: shown("StaticTextMapName")?,
            players: shown("ListBoxPlayers")?,
        };
        let [sessions, entry, players, lines, line] = [
            named("ListboxGames")?,
            named("TextEntryPlayerName")?,
            named("ListboxPlayers")?,
            named("ListboxChatWindowLanLobby")?,
            named("TextEntryChat")?,
        ];
        let [join, back, host, clear, send] = [
            named("ButtonJoin")?,
            named("ButtonBack")?,
            named("ButtonHost")?,
            named("ButtonClear")?,
            named("ButtonEmote")?,
        ];
        let layout = import.layout(lobby)?;
        let name = DeclaredName::new("lan_lobby").expect("a layout's name is a name");
        let menu = LobbyMenu::new(LobbyMenuFields {
            layout: name.clone(),
            sessions,
            join,
            back,
            host: Some(host),
            name: Some(LobbyName {
                entry,
                clear: Some(clear),
            }),
            players: Some(players),
            chat: Some(LobbyChat {
                lines,
                entry: line,
                send: Some(send),
            }),
            session: Some(session),
        })?;
        Ok(Self { name, layout, menu })
    }
}
