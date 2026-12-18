use campfire_common::PackageFingerprint;

use crate::lobby_event::error::LobbyEventError;
use crate::lobby_event::presence_state::PresenceState;
use crate::lobby_event::{LobbyHead, LobbyTag};
use crate::main_key::MainKey;
use crate::nostr_event::NostrEvent;
use crate::nostr_event::error::TagError;
use crate::signer::Signer;
use crate::trimmed_text::PlayerName;

/// What a player says of themself in a mode's lobby: the mode, whether they are in its lobby,
/// and their name, when they set one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresenceFields {
    pub mode: PackageFingerprint,
    pub state: PresenceState,
    pub name: Option<PlayerName>,
}

/// A player's presence in a mode's lobby: a Nostr event of the presence's kind, addressable by
/// the mode's fingerprint, signed by the player's main key, and expiring by NIP-40's tag
/// (05-protocol-spec.md, Presence is an addressable event).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LobbyPresence {
    event: NostrEvent,
    author: MainKey,
    fields: PresenceFields,
    /// Unix seconds.
    expires_at: u64,
}

impl LobbyPresence {
    /// The presence's kind, addressable, so a relay keeps the newest of each player's lobby.
    pub const KIND: u16 = 32_711;

    /// How long a presence stays, in seconds: twice the time between two of a player in the
    /// lobby, so one that is lost does not drop them.
    pub const LIFETIME_S: u64 = 120;

    /// `fields` signed by `main`, the player's main key, at `created_at`, in Unix seconds,
    /// expiring a lifetime later. A presence of one who left too: a relay refuses an event that
    /// expired as it comes, so one that expires at once would leave the last one.
    pub fn sign(main: &Signer, fields: &PresenceFields, created_at: u64) -> Self {
        let expires_at = created_at + Self::LIFETIME_S;
        let mode = fields.mode.to_string();
        let tags = [
            LobbyTag::Lobby.of(mode.clone()),
            LobbyTag::Mode.of(mode),
            LobbyTag::Expiration.of(expires_at.to_string()),
            LobbyTag::State.of(fields.state.name().to_owned()),
        ];
        let name = (fields.name.as_ref()).map(|name| LobbyTag::Name.of(name.to_string()));
        let tags = tags.into_iter().chain(name).collect();
        let event = NostrEvent::sign(main, created_at, Self::KIND, tags, String::new());
        Self::from_event(event).expect("a signed presence reads back")
    }

    /// The presence `event` holds, once its id and signature hold, its kind is the presence's,
    /// its `d` tag is its mode's, and each field's tag holds one value of its format, a name the
    /// one its player set. Other tags and the content are ignored.
    pub fn from_event(event: NostrEvent) -> Result<Self, LobbyEventError> {
        let LobbyHead { author, mode } = LobbyHead::of(&event, Self::KIND)?;
        let lobby: PackageFingerprint = LobbyTag::Lobby.parsed(&event)?;
        if lobby != mode {
            return Err(LobbyTag::Lobby.error(TagError::Malformed));
        }
        let name = match event.tag(LobbyTag::Name.name()) {
            Ok(text) => {
                let name = PlayerName::new(text)
                    .ok()
                    .filter(|name| name.as_str() == text);
                Some(name.ok_or(LobbyTag::Name.error(TagError::Malformed))?)
            }
            Err(TagError::Missing) => None,
            Err(error) => return Err(LobbyTag::Name.error(error)),
        };
        let fields = PresenceFields {
            mode,
            state: LobbyTag::State.parsed(&event)?,
            name,
        };
        let expires_at = (event.decimal(LobbyTag::Expiration.name()))
            .map_err(|error| LobbyTag::Expiration.error(error))?;
        Ok(Self {
            event,
            author,
            fields,
            expires_at,
        })
    }

    pub const fn event(&self) -> &NostrEvent {
        &self.event
    }

    /// The key of the player, who signed it.
    pub const fn author(&self) -> &MainKey {
        &self.author
    }

    pub const fn fields(&self) -> &PresenceFields {
        &self.fields
    }

    /// When it expires, in Unix seconds.
    pub const fn expires_at(&self) -> u64 {
        self.expires_at
    }

    /// Whether its player is in the lobby at `now`, in Unix seconds: it says so and has not
    /// expired.
    pub fn here(&self, now: u64) -> bool {
        self.fields.state == PresenceState::Here && now < self.expires_at
    }
}
