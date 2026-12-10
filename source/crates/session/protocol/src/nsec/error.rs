use std::str::Utf8Error;

use thiserror::Error;

/// Why bytes hold no `nsec`.
#[derive(Debug, Error)]
pub enum NsecError {
    #[error("the key is no text")]
    NotText(#[source] Utf8Error),
    /// The text is not bech32 of 32 bytes: a character out of its set, mixed case, another
    /// length, no separator, or a padding bit set.
    #[error("the key is no bech32 of 32 bytes")]
    NotBech32,
    /// The text is bech32 under another prefix than `nsec`, as an `npub`.
    #[error("the key is not an nsec")]
    WrongPrefix,
    #[error("the key's checksum does not hold")]
    WrongChecksum,
    /// The 32 bytes are no secp256k1 secret key: zero, or not below the group's order.
    #[error("the key is no secret key")]
    NotKey,
}
