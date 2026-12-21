use std::str;

use secp256k1::Keypair;
use zeroize::Zeroizing;

use crate::entropy::Entropy;
use crate::nsec::error::NsecError;
use crate::signer::Signer;

pub(crate) mod bech32;
pub(crate) mod error;

/// NIP-19's prefix of a secret key.
const NSEC: &str = "nsec";

/// The characters of an `nsec`: its prefix `nsec`, the separator `1`, the 32-byte key in 52
/// characters of 5 bits each, and a checksum of 6.
const NSEC_LEN: usize = NSEC.len() + 1 + bech32::GROUPS + bech32::CHECKSUM;

/// The most bytes a key file may hold: an `nsec`, and as many again of the white space around
/// it, which `decode_nsec` trims and an editor may add.
pub const MAX_NSEC_FILE_LEN: usize = 2 * NSEC_LEN;

/// The text of `signer`'s key in a key file, a NIP-19 `nsec` and a newline, in a buffer zeroed
/// when dropped, as is each copy of the key made on the way.
pub fn encode_nsec(signer: &Signer) -> Zeroizing<String> {
    let bytes = signer.secret_bytes();
    // Sized whole, so no character grows the buffer and leaves a copy behind.
    let mut text = Zeroizing::new(String::with_capacity(NSEC_LEN + 1));
    bech32::encode(NSEC, &bytes, &mut text);
    text.push('\n');
    debug_assert_eq!(text.len(), NSEC_LEN + 1);
    text
}

/// The signer of the key `bytes` of a key file hold, whose signatures draw on `entropy`: an
/// `nsec`, in one case, with any white space around it. The key goes straight into its signer,
/// its one owner, and each copy of the secret made on the way is zeroed as it drops.
pub fn decode_nsec(bytes: &[u8], entropy: Entropy) -> Result<Signer, NsecError> {
    let text = str::from_utf8(bytes).map_err(NsecError::NotText)?;
    let bytes = bech32::decode(NSEC, text.trim())?;
    let key = Keypair::from_secret_bytes(*bytes).map_err(|_| NsecError::NotKey)?;
    Ok(Signer::new(key, entropy))
}

#[cfg(test)]
mod tests;
