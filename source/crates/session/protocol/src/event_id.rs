use campfire_common::{ContentMeaning, Meaning, Value32};

/// A Nostr event's id, NIP-01's: the SHA-256 of the event's fields.
pub type EventId = Value32<EventIdMeaning>;

/// The meaning of an `EventId`.
#[derive(Debug)]
pub enum EventIdMeaning {}

impl Meaning for EventIdMeaning {
    const NAME: &'static str = "EventId";
}

/// An event's id is the SHA-256 of its fields.
impl ContentMeaning for EventIdMeaning {}
