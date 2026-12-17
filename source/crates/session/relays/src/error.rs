use std::io;
use std::time::Duration;

use thiserror::Error;

use campfire_protocol::RelayUrl;

/// Why a link to a relay does not open or ends.
#[derive(Debug, Error)]
pub enum LinkError {
    /// The relay's host names no address.
    #[error("the relay's host names no address")]
    Resolve(#[source] io::Error),
    /// No address of the relay's host takes a TCP connection in time.
    #[error("the relay takes no connection")]
    Connect(#[source] io::Error),
    /// The relay's host is no name TLS checks a certificate for.
    #[error("the relay's host is no TLS name")]
    TlsName,
    /// The WebSocket's handshake fails, its TLS's among it.
    #[error("the relay's WebSocket does not open")]
    Handshake(#[source] Box<tungstenite::Error>),
    /// The WebSocket fails, or its relay closes it.
    #[error("the relay's WebSocket ends")]
    Socket(#[source] Box<tungstenite::Error>),
    /// The relay closes the link's subscription.
    #[error("the relay closes the subscription")]
    Closed,
}

/// Why a relay does not take an event the writer published to it.
#[derive(Debug, Error)]
pub enum PublishCause {
    #[error("the link fails")]
    Link(#[source] LinkError),
    /// The relay answers that it does not take the event, with its reason.
    #[error("the relay refuses the event: {0}")]
    Refused(String),
    /// The relay does not answer within the writer's wait.
    #[error("the relay does not answer in time")]
    NoAnswer,
}

/// A relay that did not take an event.
#[derive(Debug, Error)]
#[error("{relay} does not take the event")]
pub struct RelayFailure {
    pub relay: RelayUrl,
    #[source]
    pub cause: PublishCause,
}

/// Why the writer's last event did not reach every relay.
#[derive(Debug, Error)]
pub enum RelayPublishError {
    /// The relays that did not take it, each with its cause.
    #[error("{} of the relays do not take the event", failures.len())]
    Relays { failures: Vec<RelayFailure> },
    /// The writer's close waited `waited` and its worker had not published it.
    #[error("the event is not published after {waited:?}")]
    Unwritten { waited: Duration },
}
