use bytes::Bytes;
use rustls::AlertDescription;
use rustls::quic::{Connection, KeyChange, Keys, Space};

use crate::crypto_stream::{CryptoSend, CryptoStream};
use crate::handshake_packet::{self, HANDSHAKE_DATA, ID_LEN, INITIAL_DATA, Padding};

/// A key epoch of a handshake: the first, in the clear, and the handshake's own, sealed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyEpoch {
    Initial,
    Handshake,
}

/// One epoch's handshake data, each way.
#[derive(Debug, Default)]
struct EpochData {
    received: CryptoStream,
    sent: CryptoSend,
}

/// One side's TLS handshake and its carriage: the handshake data of each epoch in order, and the
/// packets TLS's own goes in, which a client and a server cut and number alike.
#[derive(Debug)]
pub(crate) struct HandshakeTransport {
    id: [u8; ID_LEN],
    tls: Connection,
    initial: EpochData,
    handshake: EpochData,
    /// The number of the next `Handshake` packet.
    number: u16,
}

impl HandshakeTransport {
    /// The carriage of handshake `id`, whose `tls` wrote nothing the carriage sends yet: a
    /// client's hello goes in `Initial`s of its own, each with its token.
    pub(crate) fn new(id: [u8; ID_LEN], tls: Connection) -> Self {
        Self {
            id,
            tls,
            initial: EpochData::default(),
            handshake: EpochData::default(),
            number: 0,
        }
    }

    pub(crate) const fn id(&self) -> [u8; ID_LEN] {
        self.id
    }

    pub(crate) const fn tls(&self) -> &Connection {
        &self.tls
    }

    /// Takes `data` of `epoch`'s handshake from `offset`, and has TLS read what now follows what
    /// it read: whether that was anything, or the alert TLS refuses it with.
    pub(crate) fn read(
        &mut self,
        epoch: KeyEpoch,
        offset: u32,
        data: &[u8],
    ) -> Result<bool, AlertDescription> {
        let (stream, space) = match epoch {
            KeyEpoch::Initial => (&mut self.initial.received, Space::Initial),
            KeyEpoch::Handshake => (&mut self.handshake.received, Space::Handshake),
        };
        let mut plain = Vec::new();
        stream.push(offset, data, &mut plain);
        if plain.is_empty() {
            return Ok(false);
        }
        match self.tls.read_hs_in_space(&plain, space) {
            Ok(()) => Ok(true),
            Err(_) => Err(self.alert()),
        }
    }

    /// Takes what TLS writes next and appends it to `out` in packets: `Handshake` packets sealed
    /// with `keys`, or with none the `Initial`s of a server's answer, unpadded and with no token.
    /// The keys TLS changed to after it.
    pub(crate) fn write(&mut self, keys: Option<&Keys>, out: &mut Vec<Bytes>) -> Option<KeyChange> {
        let mut written = Vec::new();
        let change = self.tls.write_hs(&mut written);
        match keys {
            None => {
                for chunk in written.chunks(INITIAL_DATA) {
                    let offset = self.initial.sent.take(chunk.len());
                    out.push(handshake_packet::initial(
                        self.id,
                        None,
                        offset,
                        chunk,
                        Padding::Unpadded,
                    ));
                }
            }
            Some(keys) => {
                for chunk in written.chunks(HANDSHAKE_DATA) {
                    let offset = self.handshake.sent.take(chunk.len());
                    out.push(handshake_packet::handshake(
                        self.id,
                        self.number,
                        offset,
                        chunk,
                        keys.local.packet.as_ref(),
                    ));
                    self.number = self.number.wrapping_add(1);
                }
            }
        }
        change
    }

    /// The alert TLS raised, or `internal_error` for a failure TLS did not see.
    pub(crate) fn alert(&self) -> AlertDescription {
        self.tls.alert().unwrap_or(AlertDescription::InternalError)
    }

    /// The packet that tells the peer the handshake ended by `alert`.
    pub(crate) fn alert_packet(&self, alert: AlertDescription) -> Bytes {
        handshake_packet::alert(self.id, u8::from(alert))
    }
}
