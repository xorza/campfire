//! A client's handshake: its hello in `Initial`s, a Retry's token, the server's flight, and its
//! own end.

use core::net::SocketAddr;
use core::time::Duration;
use std::sync::Arc;

use bytes::Bytes;
use campfire_common::{ChannelBinding, Secret};
use campfire_net_core::Instant;
use campfire_net_packets::{
    ClientEstablish, Datagram, Establish, Established, EstablishedRoute, Establishing, Outbound,
    Protection, ReadCost,
};
use campfire_net_payload::UnlinkReason;
use campfire_random::Random;
use rustls::AlertDescription;
use rustls::pki_types::ServerName;
use rustls::quic::{ClientConnection, Connection, KeyChange, Keys, Version};

use crate::address_token::TOKEN_LEN;
use crate::alert;
use crate::crypto_stream::CryptoSend;
use crate::handshake_packet::{self, CryptoFrame, HandshakePacket, ID_LEN, Padding};
use crate::rustls_seal::RustlsSeal;
use crate::secure_establishment::handshake_transport::{HandshakeTransport, KeyEpoch};
use crate::secure_establishment::resend_timer::ResendTimer;
use crate::secure_establishment::{binding, seal};
use crate::transport_params::{self, ServerParams};

/// A client's side of its handshakes, one at a time.
#[derive(Debug)]
pub(crate) struct ClientSide {
    tls: Arc<rustls::ClientConfig>,
    name: ServerName<'static>,
    /// How long a handshake waits for its server before it fails.
    patience: Duration,
    /// The tokens the server's last handshakes gave, for the next connections.
    tokens: Vec<[u8; TOKEN_LEN]>,
    /// The OS's on a socket and a seed's on the emulated network, so a run of a seed repeats;
    /// TLS draws its own from the OS in both.
    random: Random,
    attempt: Option<Attempt>,
    /// The end of the last handshake, which the client sends again while the server sends its
    /// flight again, until it hears the packet session.
    finished: Option<Finished>,
}

#[derive(Debug)]
struct Attempt {
    transport: HandshakeTransport,
    server: SocketAddr,
    /// The `ClientHello`, in as many `Initial`s as it needs, which go again together.
    hello: Vec<u8>,
    phase: ClientPhase,
    /// When its patience ends.
    gives_up: Instant,
}

/// Where a client's handshake stands, each with what it alone holds: its hello sent, with the
/// token of a last handshake if one was left, which goes again at its timer; once a Retry came,
/// which it takes once, the hello with the Retry's token; once the server answered, which then
/// sends its flight again itself; and once TLS gave the handshake's keys, which open the rest of
/// the flight and seal the client's end.
enum ClientPhase {
    Hello {
        token: Option<[u8; TOKEN_LEN]>,
        resend: ResendTimer,
    },
    Retried {
        token: [u8; TOKEN_LEN],
        resend: ResendTimer,
    },
    ServerHello,
    Handshake {
        keys: Keys,
    },
}

impl ClientPhase {
    /// The token the hello carries, while it may go again.
    const fn token(&self) -> Option<&[u8; TOKEN_LEN]> {
        match self {
            Self::Hello { token, .. } => token.as_ref(),
            Self::Retried { token, .. } => Some(token),
            Self::ServerHello | Self::Handshake { .. } => None,
        }
    }

    /// The timer the hello goes again at; none once the server answered.
    const fn resend(&mut self) -> Option<&mut ResendTimer> {
        match self {
            Self::Hello { resend, .. } | Self::Retried { resend, .. } => Some(resend),
            Self::ServerHello | Self::Handshake { .. } => None,
        }
    }

    /// When the hello goes again; none once the server answered.
    const fn resend_at(&self) -> Option<Instant> {
        match self {
            Self::Hello { resend, .. } | Self::Retried { resend, .. } => Some(resend.at()),
            Self::ServerHello | Self::Handshake { .. } => None,
        }
    }

    const fn keys(&self) -> Option<&Keys> {
        match self {
            Self::Handshake { keys } => Some(keys),
            Self::Hello { .. } | Self::Retried { .. } | Self::ServerHello => None,
        }
    }
}

impl core::fmt::Debug for ClientPhase {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::Hello { .. } => "Hello",
            Self::Retried { .. } => "Retried",
            Self::ServerHello => "ServerHello",
            Self::Handshake { .. } => "Handshake",
        })
    }
}

#[derive(Debug)]
struct Finished {
    id: [u8; ID_LEN],
    server: SocketAddr,
    datagrams: Vec<Bytes>,
    until: Instant,
}

impl ClientSide {
    pub(crate) const fn new(
        tls: Arc<rustls::ClientConfig>,
        name: ServerName<'static>,
        patience: Duration,
        random: Random,
    ) -> Self {
        Self {
            tls,
            name,
            patience,
            tokens: Vec::new(),
            random,
            attempt: None,
            finished: None,
        }
    }

    /// Reads a datagram of the server's: a Retry, a refusal, an alert or a step of its
    /// handshake, which may end it.
    fn read(&mut self, now: Instant, datagram: Datagram, out: &mut Establishing) {
        let Datagram { from, payload, .. } = datagram;
        let Some(packet) = HandshakePacket::read(payload) else {
            return;
        };
        if let Some(finished) = &self.finished
            && from == finished.server
            && matches!(
                &packet,
                HandshakePacket::Initial { id, .. } | HandshakePacket::Handshake { id, .. }
                    if *id == finished.id
            )
        {
            for datagram in &finished.datagrams {
                out.outbound.push(Outbound {
                    from_ip: None,
                    to: finished.server,
                    datagram: datagram.clone(),
                });
            }
            return;
        }
        let Some(attempt) = self.attempt.as_mut() else {
            return;
        };
        if from != attempt.server {
            return;
        }
        let own = attempt.transport.id();
        let outcome = match packet {
            HandshakePacket::Retry { id, token } if id == own => {
                attempt.retry(now, token, out);
                Outcome::Waiting
            }
            HandshakePacket::Refuse { id } if id == own => Outcome::Failed(UnlinkReason::Refused),
            HandshakePacket::Alert { id, alert } if id == own => {
                Outcome::Failed(alert::unlink_reason(alert))
            }
            HandshakePacket::Initial {
                id, offset, data, ..
            } if id == own => {
                if matches!(
                    attempt.phase,
                    ClientPhase::Hello { .. } | ClientPhase::Retried { .. }
                ) {
                    attempt.phase = ClientPhase::ServerHello;
                }
                attempt.take(KeyEpoch::Initial, offset, &data, out)
            }
            HandshakePacket::Handshake {
                id,
                number,
                datagram,
            } if id == own => {
                let Some(keys) = attempt.phase.keys() else {
                    return;
                };
                let Some(CryptoFrame { offset, data }) =
                    HandshakePacket::open(number, datagram, keys.remote.packet.as_ref())
                else {
                    return;
                };
                attempt.take(KeyEpoch::Handshake, offset, &data, out)
            }
            _ => Outcome::Waiting,
        };
        match outcome {
            Outcome::Waiting => {}
            Outcome::Failed(reason) => {
                self.attempt = None;
                out.failed = Some(reason);
            }
            Outcome::Done(done) => {
                let attempt = self
                    .attempt
                    .take()
                    .expect("a done handshake was an attempt");
                self.tokens = done.params.tokens.to_vec();
                out.established.push(Established {
                    local: None,
                    peer: attempt.server,
                    protection: Protection::Sealed(Box::new(done.seal)),
                    route: EstablishedRoute::Client {
                        prefix: done.params.id,
                        reset_token: Secret::new(done.params.reset_token),
                    },
                    binding: Some(done.binding),
                    early: Vec::new(),
                });
                self.finished = Some(Finished {
                    id: attempt.transport.id(),
                    server: attempt.server,
                    datagrams: done.finished,
                    until: now + self.patience,
                });
            }
        }
    }
}

impl Establish for ClientSide {
    fn receive(&mut self, now: Instant, datagram: Datagram, out: &mut Establishing) -> ReadCost {
        self.read(now, datagram, out);
        ReadCost::Light
    }

    /// Sends the `Initial` again while the server is silent, and fails a handshake that waited
    /// longer than its patience.
    fn poll(&mut self, now: Instant, out: &mut Establishing) {
        if self
            .finished
            .as_ref()
            .is_some_and(|finished| now >= finished.until)
        {
            self.finished = None;
        }
        let Some(attempt) = self.attempt.as_mut() else {
            return;
        };
        if now >= attempt.gives_up {
            self.attempt = None;
            out.failed = Some(UnlinkReason::TimedOut);
            return;
        }
        if let Some(resend) = attempt.phase.resend()
            && now >= resend.at()
        {
            resend.back_off(now);
            attempt.send_hello(out);
        }
    }

    fn next_deadline(&self) -> Option<Instant> {
        let attempt = self.attempt.as_ref().map(|attempt| {
            let resend = attempt.phase.resend_at();
            resend.map_or(attempt.gives_up, |at| attempt.gives_up.min(at))
        });
        let finished = self.finished.as_ref().map(|finished| finished.until);
        attempt.into_iter().chain(finished).min()
    }

    fn ended(&mut self, _: &EstablishedRoute) {}

    /// Ends the handshake under way and tells its server `user_canceled`, which drops its side;
    /// the end of a handshake that completed still answers a server that sends its flight again.
    fn abandon(&mut self, out: &mut Establishing) {
        if let Some(attempt) = self.attempt.take() {
            attempt.send_alert(AlertDescription::UserCanceled, out);
        }
    }
}

impl ClientEstablish for ClientSide {
    /// Starts a handshake with `server` at `now`: its `Initial`, with a token of the server's
    /// last handshake if one is left.
    fn connect(&mut self, now: Instant, server: SocketAddr, out: &mut Establishing) {
        let tls = ClientConnection::new(
            Arc::clone(&self.tls),
            Version::V1,
            self.name.clone(),
            transport_params::client(),
        );
        let Ok(tls) = tls else {
            out.failed = Some(UnlinkReason::NotOpened);
            return;
        };
        let mut tls = Connection::Client(tls);
        let mut hello = Vec::new();
        let key_change = tls.write_hs(&mut hello);
        debug_assert!(key_change.is_none(), "a ClientHello changes no key");
        let attempt = Attempt {
            transport: HandshakeTransport::new(self.random.array(), tls),
            server,
            hello,
            phase: ClientPhase::Hello {
                token: self.tokens.pop(),
                resend: ResendTimer::start(now),
            },
            gives_up: now + self.patience,
        };
        attempt.send_hello(out);
        self.attempt = Some(attempt);
    }
}

/// What a datagram did to a handshake.
enum Outcome {
    Waiting,
    Failed(UnlinkReason),
    Done(Done),
}

/// A handshake that completed: its seal, the server's parameters, its binding, and the client's
/// end, sealed.
struct Done {
    seal: RustlsSeal,
    params: ServerParams,
    binding: ChannelBinding,
    finished: Vec<Bytes>,
}

impl Attempt {
    /// Sends the hello, in as many padded `Initial`s as it needs, each with the token.
    fn send_hello(&self, out: &mut Establishing) {
        let mut send = CryptoSend::default();
        for chunk in self.hello.chunks(handshake_packet::INITIAL_DATA) {
            let datagram = handshake_packet::initial(
                self.transport.id(),
                self.phase.token(),
                send.take(chunk.len()),
                chunk,
                Padding::Padded,
            );
            self.send(datagram, out);
        }
    }

    /// Takes the token of the server's Retry at `now`, the first alone, and sends the hello
    /// again with it.
    fn retry(&mut self, now: Instant, token: [u8; TOKEN_LEN], out: &mut Establishing) {
        let ClientPhase::Hello { resend, .. } = &self.phase else {
            return;
        };
        let mut resend = *resend;
        resend.restart(now);
        self.phase = ClientPhase::Retried { token, resend };
        self.send_hello(out);
    }

    /// Feeds the server's handshake `data` of `epoch` from `offset` to TLS and takes what TLS
    /// writes: the handshake keys, then the client's end and the 1-RTT keys, which complete the
    /// handshake.
    fn take(
        &mut self,
        epoch: KeyEpoch,
        offset: u32,
        data: &[u8],
        out: &mut Establishing,
    ) -> Outcome {
        match self.transport.read(epoch, offset, data) {
            Ok(false) => return Outcome::Waiting,
            Ok(true) => {}
            Err(alert) => return self.fail(alert, out),
        }
        let mut datagrams = Vec::new();
        loop {
            let keys = self.phase.keys();
            let (sealed, sent) = (keys.is_some(), datagrams.len());
            let change = self.transport.write(keys, &mut datagrams);
            // What TLS writes before the handshake's keys is a second hello, which a
            // `HelloRetryRequest` asks for and this client sends none of: its first holds a
            // share of each group a server of this code takes.
            if !sealed && datagrams.len() > sent {
                return self.fail(self.transport.alert(), out);
            }
            match change {
                Some(KeyChange::Handshake { keys }) => self.phase = ClientPhase::Handshake { keys },
                Some(KeyChange::OneRtt { keys, .. }) => return self.complete(keys, datagrams, out),
                None => break,
            }
        }
        for datagram in datagrams {
            self.send(datagram, out);
        }
        Outcome::Waiting
    }

    /// Ends the handshake TLS completed with the 1-RTT `keys`: the client's end, `finished`,
    /// goes, unless the server's parameters are none of this version, or the handshake negotiated
    /// another seal than the packet session's, which fails it by `handshake_failure`.
    fn complete(&self, keys: Keys, finished: Vec<Bytes>, out: &mut Establishing) -> Outcome {
        let tls = self.transport.tls();
        let params = tls
            .quic_transport_parameters()
            .and_then(ServerParams::decode);
        let (Some(params), false) = (params, tls.is_handshaking()) else {
            return self.fail(self.transport.alert(), out);
        };
        let Some(seal) = seal(tls, keys) else {
            return self.fail(AlertDescription::HandshakeFailure, out);
        };
        for datagram in &finished {
            self.send(datagram.clone(), out);
        }
        Outcome::Done(Done {
            seal,
            params,
            binding: binding(tls),
            finished,
        })
    }

    /// Sends `alert`, and fails by it.
    fn fail(&self, alert: AlertDescription, out: &mut Establishing) -> Outcome {
        self.send_alert(alert, out);
        Outcome::Failed(alert::unlink_reason(u8::from(alert)))
    }

    fn send_alert(&self, alert: AlertDescription, out: &mut Establishing) {
        self.send(self.transport.alert_packet(alert), out);
    }

    fn send(&self, datagram: Bytes, out: &mut Establishing) {
        out.outbound.push(Outbound {
            from_ip: None,
            to: self.server,
            datagram,
        });
    }
}
