use campfire_protocol::NostrEvent;
use serde::{Serialize, Serializer};

use crate::nostr_filter::NostrFilter;

/// What a client sends a relay, NIP-01's: an event to publish, a subscription by its id and its
/// filter, or a subscription's close.
#[derive(Debug, Clone, Copy)]
pub(crate) enum RelayCommand<'a> {
    Event(&'a NostrEvent),
    Req {
        subscription: &'a str,
        filter: &'a NostrFilter,
    },
    Close(&'a str),
}

/// NIP-01's array: its type, then its fields.
impl Serialize for RelayCommand<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match *self {
            Self::Event(event) => ("EVENT", event).serialize(serializer),
            Self::Req {
                subscription,
                filter,
            } => ("REQ", subscription, filter).serialize(serializer),
            Self::Close(subscription) => ("CLOSE", subscription).serialize(serializer),
        }
    }
}
