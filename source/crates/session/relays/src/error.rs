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
    Handshake(#[source] SocketError),
    /// The WebSocket fails, or its relay closes it.
    #[error("the relay's WebSocket ends")]
    Socket(#[source] SocketError),
    /// The relay closes the link's subscription.
    #[error("the relay closes the subscription")]
    Closed,
}

/// Why a WebSocket does not open, or ends: its stream's failure, an answer to its handshake that
/// opens no WebSocket, a frame RFC 6455 refuses, or its peer's close.
#[derive(Debug, Error)]
pub enum SocketError {
    #[error("the stream fails")]
    Io(#[from] io::Error),
    #[error("the stream ends")]
    Ended,
    #[error("the handshake passes {limit} bytes")]
    HandshakeTooLong { limit: usize },
    #[error("the handshake is no HTTP/1.1 upgrade")]
    NoHttp,
    #[error("the server answers {0}, not 101")]
    Status(u16),
    #[error("the answer upgrades to no WebSocket")]
    NoUpgrade,
    #[error("the answer's Sec-WebSocket-Accept is not the key's")]
    Accept,
    #[error("the answer names an extension or a subprotocol the request did not ask for")]
    Unasked,
    #[error("the request names no Sec-WebSocket-Key")]
    NoKey,
    #[error("a frame's mask is not its sender's")]
    Mask,
    #[error("a frame sets a reserved bit")]
    Reserved,
    #[error("a frame's opcode {0} is none of RFC 6455's")]
    Opcode(u8),
    #[error("a control frame is fragmented, or longer than 125 bytes")]
    Control,
    #[error("a frame breaks the order of a fragmented message")]
    Fragment,
    #[error("a message passes {limit} bytes")]
    TooLong { limit: usize },
    #[error("a text message is no UTF-8")]
    NoText,
    /// The peer closes the WebSocket, of the code its close names, if any.
    #[error("the peer closes the WebSocket")]
    Closed { code: Option<u16> },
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
