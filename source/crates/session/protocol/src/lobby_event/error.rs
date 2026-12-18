use thiserror::Error;

use crate::lobby_event::LobbyTag;
use crate::nostr_event::error::TagError;
use crate::trimmed_text::error::TrimmedTextError;

/// Why an event is none of a lobby's. An event comes from a relay, so each is an expected
/// failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum LobbyEventError {
    /// The event id is not the hash of the event.
    #[error("the event's id is not the hash of its event")]
    WrongId,
    /// Its author's signature does not hold over the event id.
    #[error("the event's signature does not hold under its author's key")]
    BadSignature,
    /// The event is not of the kind read.
    #[error("the event is not of the kind read")]
    WrongKind,
    #[error("the event's {} tag holds no one value of its format", tag.name())]
    Tag {
        tag: LobbyTag,
        #[source]
        error: TagError,
    },
    /// A line's text is no line of chat.
    #[error("the line's text is no line of chat")]
    Text(#[source] TrimmedTextError),
}
