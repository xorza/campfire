use campfire_common::Secret;

use crate::connection_id::ConnectionId;
use crate::stateless_reset;

/// How an established packet session's datagrams route, by its side and its IO: a prefix and a
/// reset token only on a client, an ID route only on a server (11-net-stack/api.md, A state the
/// code cannot reach is a type).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EstablishedRoute {
    /// A sealed client's: the server's connection ID starts each datagram it sends, and a
    /// stateless reset that ends in the server's token ends it. Its endpoint routes the server's
    /// datagrams by address.
    Client {
        prefix: ConnectionId,
        reset_token: Secret<{ stateless_reset::TOKEN_LEN }>,
    },
    /// A server's that checks paths: the client's datagrams start with this ID, which routes
    /// them.
    ById(ConnectionId),
    /// Routed by the peer's address: a plain packet session's.
    ByAddress,
}

impl EstablishedRoute {
    /// The connection ID each datagram this end sends starts with, which the peer's IO routes it
    /// by.
    pub(crate) const fn prefix(&self) -> Option<ConnectionId> {
        match self {
            Self::Client { prefix, .. } => Some(*prefix),
            Self::ById(_) | Self::ByAddress => None,
        }
    }

    /// The token of the peer's stateless reset.
    pub(crate) const fn reset_token(&self) -> Option<&Secret<{ stateless_reset::TOKEN_LEN }>> {
        match self {
            Self::Client { reset_token, .. } => Some(reset_token),
            Self::ById(_) | Self::ByAddress => None,
        }
    }
}
