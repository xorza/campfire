//! The crypto provider of every TLS config the crate makes.

use std::sync::Arc;

use rustls::crypto::{CryptoProvider, aws_lc_rs};
use rustls::pki_types::PrivatePkcs8KeyDer;
use rustls::sign::SigningKey;
use rustls::{CipherSuite, SupportedCipherSuite};

/// `aws-lc-rs`'s provider, its post-quantum key exchange first (11-net-stack/udp.md, TLS runs over
/// aws-lc-rs), with ChaCha20-Poly1305, the one suite a handshake seals with (11-net-stack/udp.md,
/// The AEAD is ChaCha20-Poly1305 only), then AES-128-GCM, which rustls requires of a QUIC
/// provider for RFC 9001's initial keys, which the first epoch, in the clear, does not use.
pub(crate) fn get() -> Arc<CryptoProvider> {
    Arc::new(CryptoProvider {
        cipher_suites: vec![
            aws_lc_rs::cipher_suite::TLS13_CHACHA20_POLY1305_SHA256,
            aws_lc_rs::cipher_suite::TLS13_AES_128_GCM_SHA256,
        ],
        ..aws_lc_rs::default_provider()
    })
}

/// Whether a handshake that negotiated `suite` may seal a packet session: ChaCha20-Poly1305 alone.
pub(crate) fn seals(suite: Option<SupportedCipherSuite>) -> bool {
    suite.is_some_and(|suite| suite.suite() == CipherSuite::TLS13_CHACHA20_POLY1305_SHA256)
}

/// The provider's signing key of `pkcs8`, an Ed25519 key in RFC 8410's encoding, read from the
/// caller's buffer, which zeroes it, with no copy of its own.
pub(crate) fn ed25519_key(pkcs8: &PrivatePkcs8KeyDer<'_>) -> Arc<dyn SigningKey> {
    aws_lc_rs::sign::any_eddsa_type(pkcs8).expect("aws-lc-rs loads RFC 8410's Ed25519 encoding")
}
