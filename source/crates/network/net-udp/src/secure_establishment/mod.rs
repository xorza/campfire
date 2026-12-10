//! Sealed packet sessions by a TLS 1.3 handshake in the IO's own packets (11-net-stack/udp.md, The
//! handshake is TLS 1.3 by rustls's QUIC API).

use campfire_common::ChannelBinding;
use rustls::CipherSuite;
use rustls::quic::{Connection, Keys};

use crate::rustls_seal::RustlsSeal;

pub(crate) mod client_side;
mod handshake_transport;
mod pending_handshake;
mod pending_handshakes;
mod resend_timer;
mod reset_budget;
pub(crate) mod server_side;

/// RFC 9266's `tls-exporter` binding of `tls`'s completed handshake, which both ends read alike.
fn binding(tls: &Connection) -> ChannelBinding {
    let bytes = tls
        .export_keying_material([0; 32], b"EXPORTER-Channel-Binding", Some(b""))
        .expect("a completed TLS 1.3 handshake exports 32 bytes");
    ChannelBinding::new(bytes)
}

/// The seal of the packet session `tls`'s completed handshake made, from its 1-RTT `keys`: none
/// unless it negotiated ChaCha20-Poly1305, whichever end it is, as the other end may be no code
/// of this crate (11-net-stack/udp.md, Both sides of a handshake end through one `seal`).
fn seal(tls: &Connection, keys: Keys) -> Option<RustlsSeal> {
    let suite = tls.negotiated_cipher_suite()?.suite();
    (suite == CipherSuite::TLS13_CHACHA20_POLY1305_SHA256).then(|| RustlsSeal::new(keys))
}

#[cfg(test)]
mod tests;
