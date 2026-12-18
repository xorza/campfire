use thiserror::Error;

use crate::nostr_event::error::{EventError, TagError};
use crate::server_listing::listing_tag::ListingTag;

/// Why an event is no server's listing. A listing comes from a relay, so each is an expected
/// failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ListingError {
    /// The text is no Nostr event.
    #[error("the listing is not a Nostr event")]
    NotEvent(#[source] EventError),
    /// The event id is not the hash of the event.
    #[error("the listing's id is not the hash of its event")]
    WrongId,
    /// The server's signature does not hold over the event id.
    #[error("the listing's signature does not hold under its author's key")]
    BadSignature,
    /// The event is not of the listing's kind.
    #[error("the event is not of the listing's kind")]
    WrongKind,
    /// The author's key is no curve point.
    #[error("the listing's author is no key")]
    NoKey,
    #[error("the listing's {} tag holds no one value of its format", tag.name())]
    Tag {
        tag: ListingTag,
        #[source]
        error: TagError,
    },
    /// More player slots open or held than the session plays.
    #[error("the listing holds {held} and opens {open} of {player_slots} player slots")]
    PastSlots {
        held: u16,
        open: u16,
        player_slots: u16,
    },
    /// A player or a bot holds a player slot the session does not play.
    #[error("the listing names the holder of player slot {player_slot} of {player_slots}")]
    HolderPastSlots { player_slot: u16, player_slots: u16 },
    /// A player slot's holder is not named after the last one's, each slot once in order.
    #[error("the listing names the holder of player slot {player_slot} out of order")]
    HolderOutOfOrder { player_slot: u16 },
}
