use std::fmt;
use std::str::FromStr;

use secp256k1::XOnlyPublicKey;
use serde::{Deserialize, Serialize};

use crate::public_key::error::PublicKeyError;

pub(crate) mod error;

/// A player's or a server's public key, the x of a point of secp256k1 as BIP-340 takes it, which
/// hides the curve library's type from `protocol`'s users (C-NEWTYPE-HIDE). Its text is its 32
/// bytes in lowercase hex, and its serde forms are the curve's own: that text in a text format,
/// the bytes in a binary one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PublicKey(XOnlyPublicKey);

impl PublicKey {
    pub(crate) const fn new(key: XOnlyPublicKey) -> Self {
        Self(key)
    }

    /// The key whose x is `bytes`; an error when no point of the curve has it.
    pub fn from_bytes(bytes: &[u8; 32]) -> Result<Self, PublicKeyError> {
        XOnlyPublicKey::from_byte_array(*bytes)
            .map(Self)
            .map_err(|_| PublicKeyError)
    }

    pub fn to_bytes(self) -> [u8; 32] {
        self.0.to_byte_array()
    }

    /// The curve's key, which a signature is checked against.
    pub(crate) const fn curve(&self) -> &XOnlyPublicKey {
        &self.0
    }
}

impl fmt::Display for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl FromStr for PublicKey {
    type Err = PublicKeyError;

    fn from_str(text: &str) -> Result<Self, PublicKeyError> {
        XOnlyPublicKey::from_str(text)
            .map(Self)
            .map_err(|_| PublicKeyError)
    }
}

#[cfg(test)]
mod tests;
