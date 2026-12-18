use std::fmt;

use campfire_protocol::{EventId, NostrEvent};
use serde::de::{self, IgnoredAny, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

/// What a relay sends a client, NIP-01's: an event of a subscription; whether it took an event the
/// client published, with its reason; the end of a subscription's stored events; a subscription it
/// closed, with its reason; or a notice. Each other type, as NIP-42's `AUTH`, reads as none, and
/// a field past a type's, which a later NIP may add, is skipped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RelayMessage {
    Event {
        subscription: String,
        event: NostrEvent,
    },
    Ok {
        event: EventId,
        accepted: bool,
        reason: String,
    },
    Eose {
        subscription: String,
    },
    Closed {
        subscription: String,
        reason: String,
    },
    Notice(String),
}

/// A relay's message, of a type this reads or of another, which it skips.
#[derive(Debug)]
pub(crate) struct MaybeRelayMessage(pub(crate) Option<RelayMessage>);

/// Reads NIP-01's array: its type, then its fields.
struct MessageVisitor;

impl<'de> Visitor<'de> for MessageVisitor {
    type Value = MaybeRelayMessage;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a relay's message")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<MaybeRelayMessage, A::Error> {
        let kind: String = Self::next(&mut seq)?;
        let message = match kind.as_str() {
            "EVENT" => RelayMessage::Event {
                subscription: Self::next(&mut seq)?,
                event: Self::next(&mut seq)?,
            },
            "OK" => RelayMessage::Ok {
                event: Self::next(&mut seq)?,
                accepted: Self::next(&mut seq)?,
                reason: Self::next(&mut seq)?,
            },
            "EOSE" => RelayMessage::Eose {
                subscription: Self::next(&mut seq)?,
            },
            "CLOSED" => RelayMessage::Closed {
                subscription: Self::next(&mut seq)?,
                reason: Self::next(&mut seq)?,
            },
            "NOTICE" => RelayMessage::Notice(Self::next(&mut seq)?),
            _ => {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                return Ok(MaybeRelayMessage(None));
            }
        };
        while seq.next_element::<IgnoredAny>()?.is_some() {}
        Ok(MaybeRelayMessage(Some(message)))
    }
}

impl MessageVisitor {
    /// The message's next field.
    fn next<'de, A: SeqAccess<'de>, T: Deserialize<'de>>(seq: &mut A) -> Result<T, A::Error> {
        seq.next_element()?
            .ok_or_else(|| de::Error::custom("a relay's message lacks a field"))
    }
}

impl<'de> Deserialize<'de> for MaybeRelayMessage {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_seq(MessageVisitor)
    }
}

#[cfg(test)]
mod tests;
