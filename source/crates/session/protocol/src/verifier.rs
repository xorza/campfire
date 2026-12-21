use secp256k1::schnorr;

use crate::public_key::PublicKey;
use crate::signature::Signature;
use crate::signed::{self, Signed};

/// What checks signatures, on the curve library's own context: the scratch a message of no fixed
/// length is written into, cleared and refilled, so no check allocates.
#[derive(Debug)]
pub struct Verifier {
    message: Vec<u8>,
}

impl Verifier {
    pub const fn new() -> Self {
        Self {
            message: Vec::new(),
        }
    }

    /// Whether `signature` is `key`'s over `record`, whose message it writes into its scratch.
    pub fn verifies(
        &mut self,
        signature: &Signature,
        key: &PublicKey,
        record: &impl Signed,
    ) -> bool {
        let mut message = std::mem::take(&mut self.message);
        signed::write_message(record, &mut message);
        let verifies = self.verifies_message(signature, key, &message);
        self.message = message;
        verifies
    }

    /// Whether `signature` is `key`'s over `message`, a record's as `Signed` writes it.
    pub(crate) fn verifies_message(
        &self,
        signature: &Signature,
        key: &PublicKey,
        message: &[u8],
    ) -> bool {
        let signature = schnorr::Signature::from_byte_array(signature.to_bytes());
        schnorr::verify(&signature, message, key.curve()).is_ok()
    }
}

impl Default for Verifier {
    fn default() -> Self {
        Self::new()
    }
}
