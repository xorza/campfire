use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Why a JSON text holds no Nostr event, as a log keeps or a relay sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum EventError {
    /// The text is no JSON object of an event's fields, each of its type, each once.
    #[error("the text is no well-formed event")]
    Malformed,
    /// A key or the signature is not hex of its length, or a tag has no name.
    #[error("the event breaks a rule of the protocol")]
    Invalid,
}

/// Why an event holds no one value of a tag: none, several, or a tag of no one value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum TagError {
    #[error("the event lacks the tag")]
    Missing,
    #[error("the event holds the tag more than once")]
    Repeated,
    /// The tag holds no one value, or not one of its format.
    #[error("the tag is malformed")]
    Malformed,
}
