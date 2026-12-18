use campfire_common::PackageFingerprint;

use crate::lobby_event::error::LobbyEventError;
use crate::lobby_event::{LobbyHead, LobbyTag};
use crate::main_key::MainKey;
use crate::nostr_event::NostrEvent;
use crate::signer::Signer;
use crate::trimmed_text::ChatText;

/// A line of chat in a mode's lobby: a Nostr event of the line's kind, ephemeral, signed by the
/// player's main key, whose content is its text (05-protocol-spec.md, A line of chat is an
/// ephemeral event).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LobbyLine {
    event: NostrEvent,
    author: MainKey,
    mode: PackageFingerprint,
    text: ChatText,
}

impl LobbyLine {
    /// The line's kind, ephemeral, so a relay passes it on and keeps none.
    pub const KIND: u16 = 22_711;

    /// `text` said in the lobby of `mode` by `main`, the player's main key, at `created_at`, in
    /// Unix seconds.
    pub fn sign(main: &Signer, mode: PackageFingerprint, text: &ChatText, created_at: u64) -> Self {
        let tags = vec![LobbyTag::Mode.of(mode.to_string())];
        let event = NostrEvent::sign(main, created_at, Self::KIND, tags, text.to_string());
        Self::from_event(event).expect("a signed line reads back")
    }

    /// The line `event` holds, once its id and signature hold, its kind is the line's, its mode's
    /// tag holds one value and its content is a line of chat, trimmed. Other tags are ignored.
    pub fn from_event(event: NostrEvent) -> Result<Self, LobbyEventError> {
        let LobbyHead { author, mode } = LobbyHead::of(&event, Self::KIND)?;
        let text = ChatText::new(event.content()).map_err(LobbyEventError::Text)?;
        Ok(Self {
            event,
            author,
            mode,
            text,
        })
    }

    pub const fn event(&self) -> &NostrEvent {
        &self.event
    }

    /// The key of the player who said it.
    pub const fn author(&self) -> &MainKey {
        &self.author
    }

    /// The mode whose lobby it is said in.
    pub const fn mode(&self) -> PackageFingerprint {
        self.mode
    }

    pub const fn text(&self) -> &ChatText {
        &self.text
    }
}
