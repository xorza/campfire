use thiserror::Error;

/// A text of no relay's address (relay_url's `FromStr` says which).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{text:?} is no relay's address: wss:// or ws://, a host, and a port of its own")]
pub struct RelayUrlError {
    pub text: String,
}
