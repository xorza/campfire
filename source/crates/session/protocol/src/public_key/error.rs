use thiserror::Error;

/// The text or the bytes are no public key: the curve library tells no hex of 32 bytes from a
/// value that is the x of no point of the curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("no public key: 32 bytes in hex, the x of a point of secp256k1")]
pub struct PublicKeyError;
