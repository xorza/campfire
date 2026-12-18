use std::str::FromStr;

use campfire_common::PackageFingerprint;

use crate::lobby_event::error::LobbyEventError;
use crate::main_key::MainKey;
use crate::nostr_event::NostrEvent;
use crate::nostr_event::error::TagError;

pub(crate) mod error;
pub(crate) mod lobby_line;
pub(crate) mod lobby_presence;
pub(crate) mod presence_state;

/// A tag of an event of a mode's lobby that carries one of its fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LobbyTag {
    /// NIP-01's `d`, which makes a presence addressable: its mode's fingerprint.
    Lobby,
    /// The mode's fingerprint, under a letter a relay indexes.
    Mode,
    /// NIP-40's tag, in Unix seconds.
    Expiration,
    /// Whether the player is in the lobby or left it.
    State,
    /// The player's name, which a presence may hold.
    Name,
}

/// What each event of a lobby holds: its author's key and the mode whose lobby it is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LobbyHead {
    author: MainKey,
    mode: PackageFingerprint,
}

impl LobbyTag {
    /// The tag's name, as the event writes it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Lobby => "d",
            Self::Mode => "f",
            Self::Expiration => "expiration",
            Self::State => "state",
            Self::Name => "name",
        }
    }

    /// This tag of `value`.
    fn of(self, value: String) -> Vec<String> {
        vec![self.name().to_owned(), value]
    }

    /// The one value of this tag of `event`, read as a `T`.
    fn parsed<T: FromStr>(self, event: &NostrEvent) -> Result<T, LobbyEventError> {
        let text = event.tag(self.name()).map_err(|error| self.error(error))?;
        text.parse().map_err(|_| self.error(TagError::Malformed))
    }

    const fn error(self, error: TagError) -> LobbyEventError {
        LobbyEventError::Tag { tag: self, error }
    }
}

impl LobbyHead {
    /// The head of `event`, once its id and signature hold and its kind is `kind`.
    fn of(event: &NostrEvent, kind: u16) -> Result<Self, LobbyEventError> {
        if !event.id_holds() {
            return Err(LobbyEventError::WrongId);
        }
        if !event.signature_holds() {
            return Err(LobbyEventError::BadSignature);
        }
        if event.kind() != kind {
            return Err(LobbyEventError::WrongKind);
        }
        Ok(Self {
            author: MainKey::new(event.author().get()),
            mode: LobbyTag::Mode.parsed(event)?,
        })
    }
}

#[cfg(test)]
mod tests;
