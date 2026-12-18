use campfire_common::DeclaredName;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::error::LobbyMenuError;

/// The shell's lobby: its layout, its list of the sessions listed on the player's relays, its
/// buttons that join the chosen session and go back to the main menu, its button that hosts a
/// session, when it has one, where the player sets their name, the list of the players in the
/// lobby, its chat, and what it shows of the chosen session (02-engine-core.md, The lobby is a
/// screen of the shell; 02-engine-core.md, The name is a setting; 05-protocol-spec.md, Presence is
/// an addressable event; 05-protocol-spec.md, A line of chat is an ephemeral event;
/// 05-protocol-spec.md, A listing names its players; 08-sessions.md, The host's server runs in the
/// client).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct LobbyMenu {
    fields: LobbyMenuFields,
}

/// What a lobby is made of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LobbyMenuFields {
    pub layout: DeclaredName,
    pub sessions: DeclaredName,
    pub join: DeclaredName,
    pub back: DeclaredName,
    /// The button that opens the setup of a session the player hosts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<DeclaredName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<LobbyName>,
    /// The list of the players in the lobby.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub players: Option<DeclaredName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat: Option<LobbyChat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<LobbySession>,
}

/// What the lobby shows of the chosen session: the window that holds it, hidden while none is
/// chosen; the texts of its host's name and its map's; and the list of its players.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LobbySession {
    pub window: DeclaredName,
    pub host: DeclaredName,
    pub map: DeclaredName,
    pub players: DeclaredName,
}

/// The lobby's chat: the list of its lines, the entry field of the player's line, and the button
/// that sends it, when the lobby has one, as Enter does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LobbyChat {
    pub lines: DeclaredName,
    pub entry: DeclaredName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send: Option<DeclaredName>,
}

/// Where the player sets their name: the entry field that shows and takes it, and the button
/// that empties it, when the lobby has one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LobbyName {
    pub entry: DeclaredName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clear: Option<DeclaredName>,
}

impl LobbyMenu {
    /// The lobby of `fields`; an error for a window bound twice.
    pub fn new(fields: LobbyMenuFields) -> Result<Self, LobbyMenuError> {
        let windows: Vec<&DeclaredName> = fields.windows().collect();
        for (at, window) in windows.iter().enumerate() {
            if windows[..at].contains(window) {
                return Err(LobbyMenuError::WindowTwice((*window).clone()));
            }
        }
        Ok(Self { fields })
    }

    pub const fn fields(&self) -> &LobbyMenuFields {
        &self.fields
    }
}

impl LobbyMenuFields {
    /// Each window the lobby binds, in the order of its fields.
    pub fn windows(&self) -> impl Iterator<Item = &DeclaredName> {
        let (name, chat) = (self.name.as_ref(), self.chat.as_ref());
        let session = self.session.as_ref().into_iter().flat_map(|session| {
            [
                &session.window,
                &session.host,
                &session.map,
                &session.players,
            ]
        });
        [&self.sessions, &self.join, &self.back]
            .into_iter()
            .chain(self.host.as_ref())
            .chain(name.map(|name| &name.entry))
            .chain(name.and_then(|name| name.clear.as_ref()))
            .chain(self.players.as_ref())
            .chain(chat.map(|chat| &chat.lines))
            .chain(chat.map(|chat| &chat.entry))
            .chain(chat.and_then(|chat| chat.send.as_ref()))
            .chain(session)
    }
}

/// A package's file is untrusted, so a lobby `new` refuses fails to read.
impl<'de> Deserialize<'de> for LobbyMenu {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let fields = LobbyMenuFields::deserialize(deserializer)?;
        Self::new(fields).map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests;
