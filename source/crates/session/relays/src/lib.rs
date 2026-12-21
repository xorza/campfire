//! Links to Nostr relays: NIP-01's messages on a WebSocket of the crate's own over TCP and, for
//! `wss`, rustls, a writer that publishes the newest of its events to each of its relays and a
//! reader that holds a subscription's events from each of its relays, each on workers of its own
//! (02-engine-core.md, The relays' link is our WebSocket over rustls).

mod error;
mod nostr_filter;
mod relay_command;
mod relay_link;
mod relay_message;
mod relay_reader;
mod relay_tls;
mod relay_writer;
#[cfg(feature = "internals")]
mod test_relay;
mod web_socket;

pub use crate::error::{LinkError, PublishCause, RelayFailure, RelayPublishError, SocketError};
pub use crate::nostr_filter::{NostrFilter, TagFilter};
pub use crate::relay_reader::RelayReader;
pub use crate::relay_writer::RelayWriter;

/// The most relays a reader reads or a writer writes to, a worker each.
pub const MOST_RELAYS: usize = 16;

#[cfg(feature = "internals")]
pub mod internals {
    pub use crate::test_relay::TestRelay;
}

#[cfg(test)]
mod tests;
