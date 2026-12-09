use core::net::{IpAddr, SocketAddr};

use bytes::{Bytes, BytesMut};
use campfire_net_core::Instant;
use campfire_net_packets::{
    ConnectionId, Datagram, Established, Establishing, Outbound, Protection,
};
use rustls::AlertDescription;
use rustls::quic::{Connection, KeyChange, Keys};

use crate::handshake_packet::{self, CryptoFrame, HandshakePacket, ID_LEN};
use crate::secure_establishment::handshake_transport::{HandshakeTransport, KeyEpoch};
use crate::secure_establishment::resend_timer::ResendTimer;
use crate::secure_establishment::{binding, seal};
use crate::transport_params;

/// The most sealed datagrams a pending handshake holds for its packet session: a client's first
/// frame, past which the session's loss recovery sends again what it dropped.
const EARLY_DATAGRAMS: usize = 8;

/// A pending handshake's client: its address, and the handshake ID it chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PendingKey {
    pub(crate) from: SocketAddr,
    pub(crate) id: [u8; ID_LEN],
}

/// What a pending handshake starts from.
#[derive(Debug)]
pub(crate) struct PendingStart {
    pub(crate) key: PendingKey,
    /// The local address the client's datagrams came to, which the server's answers leave from.
    pub(crate) local: Option<IpAddr>,
    pub(crate) tls: Connection,
    pub(crate) connection_id: ConnectionId,
    /// When its patience ends.
    pub(crate) gives_up: Instant,
}

/// A handshake a server holds until its client's end comes, or its patience ends.
#[derive(Debug)]
pub(crate) struct PendingHandshake {
    transport: HandshakeTransport,
    from: SocketAddr,
    local: Option<IpAddr>,
    connection_id: ConnectionId,
    phase: ServerPhase,
    /// The client's sealed datagrams that came before the handshake's end, for its packet session.
    early: Vec<Datagram>,
    gives_up: Instant,
}

/// Where a pending handshake stands: reading the client's hello, which may span `Initial`s, then
/// its flight written, which goes again at its timer until the client's end arrives. The keys
/// and the timer are the flight's: none exists before it.
enum ServerPhase {
    Hello,
    Flight {
        datagrams: Vec<Bytes>,
        handshake: Keys,
        one_rtt: Keys,
        resend: ResendTimer,
    },
}

impl core::fmt::Debug for ServerPhase {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Hello => f.write_str("Hello"),
            Self::Flight {
                datagrams, resend, ..
            } => f
                .debug_struct("Flight")
                .field("datagrams", &datagrams.len())
                .field("resend", resend)
                .finish_non_exhaustive(),
        }
    }
}

/// What a packet or a timer did to a pending handshake.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PendingStep {
    /// It waits for more.
    Going,
    /// It ended, and what it had to tell its client went.
    Ended,
    /// The client's end came: it finishes.
    Finished,
}

impl PendingHandshake {
    pub(crate) fn new(start: PendingStart) -> Self {
        let PendingStart {
            key,
            local,
            tls,
            connection_id,
            gives_up,
        } = start;
        Self {
            transport: HandshakeTransport::new(key.id, tls),
            from: key.from,
            local,
            connection_id,
            phase: ServerPhase::Hello,
            early: Vec::new(),
            gives_up,
        }
    }

    pub(crate) const fn key(&self) -> PendingKey {
        PendingKey {
            from: self.from,
            id: self.transport.id(),
        }
    }

    pub(crate) const fn connection_id(&self) -> ConnectionId {
        self.connection_id
    }

    /// When its timer is due: its patience's end, or its flight's resend if that comes first.
    pub(crate) fn deadline(&self) -> Instant {
        match &self.phase {
            ServerPhase::Hello => self.gives_up,
            ServerPhase::Flight { resend, .. } => self.gives_up.min(resend.at()),
        }
    }

    /// Takes an `Initial`'s `data` from `offset` at `now`: into the hello, and once TLS read the
    /// whole hello, which names the client's parameters, the flight is written and sent; one
    /// that comes after the flight asks for it again, as quinn routes a pending connection's
    /// later `Initial`s to its `Incoming`.
    pub(crate) fn take_initial(
        &mut self,
        now: Instant,
        offset: u32,
        data: &[u8],
        out: &mut Establishing,
    ) -> PendingStep {
        if matches!(self.phase, ServerPhase::Flight { .. }) {
            self.resend(out);
            return PendingStep::Going;
        }
        match self.transport.read(KeyEpoch::Initial, offset, data) {
            Ok(false) => return PendingStep::Going,
            Ok(true) => {}
            Err(alert) => return self.fail(alert, out),
        }
        match self.transport.tls().quic_transport_parameters() {
            None => PendingStep::Going,
            Some(params) if transport_params::is_client(params) => self.write_flight(now, out),
            Some(_) => self.fail(self.transport.alert(), out),
        }
    }

    /// Writes what TLS answers the whole hello with, and sends it: the `ServerHello` in the
    /// first epoch, the rest of the server's flight in the handshake's, which give the keys of
    /// both the handshake and the packet session.
    fn write_flight(&mut self, now: Instant, out: &mut Establishing) -> PendingStep {
        let mut datagrams = Vec::new();
        let (mut handshake, mut one_rtt) = (None, None);
        loop {
            match self.transport.write(handshake.as_ref(), &mut datagrams) {
                Some(KeyChange::Handshake { keys }) => handshake = Some(keys),
                Some(KeyChange::OneRtt { keys, .. }) => one_rtt = Some(keys),
                None => break,
            }
        }
        let (Some(handshake), Some(one_rtt)) = (handshake, one_rtt) else {
            return self.fail(self.transport.alert(), out);
        };
        self.phase = ServerPhase::Flight {
            datagrams,
            handshake,
            one_rtt,
            resend: ResendTimer::start(now),
        };
        self.resend(out);
        PendingStep::Going
    }

    /// Takes a `Handshake` packet `number` of the client's: its end, once TLS read it whole.
    pub(crate) fn take_handshake(
        &mut self,
        number: u16,
        datagram: BytesMut,
        out: &mut Establishing,
    ) -> PendingStep {
        let ServerPhase::Flight { handshake, .. } = &self.phase else {
            return PendingStep::Going;
        };
        let Some(CryptoFrame { offset, data }) =
            HandshakePacket::open(number, datagram, handshake.remote.packet.as_ref())
        else {
            return PendingStep::Going;
        };
        match self.transport.read(KeyEpoch::Handshake, offset, &data) {
            Ok(true) if !self.transport.tls().is_handshaking() => PendingStep::Finished,
            Ok(_) => PendingStep::Going,
            Err(alert) => self.fail(alert, out),
        }
    }

    /// Its timer fired at `now`: its flight goes again, the next time twice as late, or its
    /// patience ended, with nothing to tell a client that left.
    pub(crate) fn fire(&mut self, now: Instant, out: &mut Establishing) -> PendingStep {
        if now >= self.gives_up {
            return PendingStep::Ended;
        }
        if let ServerPhase::Flight { resend, .. } = &mut self.phase {
            resend.back_off(now);
        }
        self.resend(out);
        PendingStep::Going
    }

    /// Holds a sealed datagram of the client's that came before its handshake's end, the first
    /// `EARLY_DATAGRAMS` of them, as RFC 9001 §5.7 lets a server keep the 1-RTT packets that
    /// come before its handshake's end (11-net-stack/udp.md, A pending handshake holds its early
    /// datagrams).
    pub(crate) fn hold_early(&mut self, datagram: &Datagram) {
        if self.early.len() < EARLY_DATAGRAMS {
            self.early.push(datagram.clone());
        }
    }

    /// Ends the handshake whose client's end came: its packet session goes to `out`, and keeps
    /// its connection ID; one that negotiated another seal tells its client `handshake_failure`
    /// and gives the connection ID back.
    pub(crate) fn finish(self, out: &mut Establishing) -> Result<(), ConnectionId> {
        let ServerPhase::Flight { one_rtt, .. } = self.phase else {
            unreachable!("a client's end comes after the flight");
        };
        let tls = self.transport.tls();
        let Some(seal) = seal(tls, one_rtt) else {
            let alert = self
                .transport
                .alert_packet(AlertDescription::HandshakeFailure);
            Self::send(out, self.from, self.local, alert);
            return Err(self.connection_id);
        };
        out.established.push(Established {
            peer: self.from,
            local: self.local,
            protection: Protection::Sealed(Box::new(seal)),
            prefix: None,
            route: Some(self.connection_id),
            reset_token: None,
            binding: Some(binding(tls)),
            early: self.early,
        });
        Ok(())
    }

    /// Tells its client the server takes it no more, as a server that stopped tells a new one.
    pub(crate) fn refuse(&self, out: &mut Establishing) {
        let refuse = handshake_packet::refuse(self.transport.id());
        Self::send(out, self.from, self.local, refuse);
    }

    /// Sends `alert`, which ends the handshake.
    fn fail(&self, alert: AlertDescription, out: &mut Establishing) -> PendingStep {
        let alert = self.transport.alert_packet(alert);
        Self::send(out, self.from, self.local, alert);
        PendingStep::Ended
    }

    /// Sends its flight again; none while it reads the hello.
    fn resend(&self, out: &mut Establishing) {
        let ServerPhase::Flight { datagrams, .. } = &self.phase else {
            return;
        };
        for datagram in datagrams {
            Self::send(out, self.from, self.local, datagram.clone());
        }
    }

    fn send(out: &mut Establishing, to: SocketAddr, from_ip: Option<IpAddr>, datagram: Bytes) {
        out.outbound.push(Outbound {
            to,
            from_ip,
            datagram,
        });
    }
}
