//! Links to Nostr relays: NIP-01's messages on a WebSocket of tungstenite over TCP and, for
//! `wss`, rustls, a writer that publishes the newest of its events to each of its relays and a
//! reader that holds a subscription's events from each of its relays, each on workers of its own
//! (lobby.md, The relays' link is tungstenite over rustls).

mod error;
mod nostr_filter;
mod relay_command;
mod relay_link;
mod relay_message;
mod relay_reader;
mod relay_url;
mod relay_writer;
#[cfg(feature = "internals")]
mod test_relay;

pub use crate::error::{LinkError, PublishCause, RelayFailure, RelayPublishError};
pub use crate::nostr_filter::{NostrFilter, TagFilter};
pub use crate::relay_reader::RelayReader;
pub use crate::relay_url::RelayUrl;
pub use crate::relay_url::error::RelayUrlError;
pub use crate::relay_writer::RelayWriter;

#[cfg(feature = "internals")]
pub mod internals {
    pub use crate::test_relay::TestRelay;
}

#[cfg(test)]
mod tests;
