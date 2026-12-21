//! A server's side of its handshakes: a Retry for each new address, a token's check, the
//! admission, the server's flight, and a stateless reset for a packet session it no longer holds.

use core::net::{IpAddr, SocketAddr};
use core::time::Duration;
use std::sync::Arc;

use bytes::Bytes;
use campfire_common::Secret;
use campfire_net_core::Instant;
use campfire_net_packets::{
    ConnectionId, Datagram, Establish, EstablishedRoute, Establishing, MIN_RESET_LEN, Outbound,
    PathCheck, ReadCost, ServerEstablish,
};
use campfire_random::Random;
use rustls::quic::{Connection, ServerConnection, Version};

use crate::address_token::{NEXT_LIFETIME, RETRY_LIFETIME, TokenKey, TokenKind};
use crate::admission::Admission;
use crate::admission_setup::AdmissionSetup;
use crate::handshake_packet::{self, HandshakePacket, ID_LEN, PADDED_INITIAL};
use crate::reset_key::ResetKey;
use crate::secure_establishment::pending_handshake::{
    PendingHandshake, PendingKey, PendingStart, PendingStep,
};
use crate::secure_establishment::pending_handshakes::PendingHandshakes;
use crate::secure_establishment::reset_budget::ResetBudget;
use crate::transport_params::{ServerParams, TOKENS};
use crate::used_tokens::UsedTokens;

/// The longest stateless reset a server sends, whatever the packet it answers.
const MAX_RESET_LEN: usize = 64;

/// The most handshakes a server holds pending at once, each a TLS connection for its patience:
/// one past it is refused before it starts, as quinn's `max_incoming` bounds them
/// (11-net-stack/udp.md, A server bounds its pending handshakes).
pub(crate) const MAX_PENDING: usize = 1024;

/// A server's side of its handshakes.
#[derive(Debug)]
pub(crate) struct ServerSide {
    tls: Arc<rustls::ServerConfig>,
    token_key: TokenKey,
    used: UsedTokens,
    reset_key: ResetKey,
    /// Who holds each connection ID, a live packet session or a pending handshake, and what
    /// each address may still start.
    admission: Admission,
    /// How long a handshake waits for its client before it goes.
    patience: Duration,
    pending: PendingHandshakes,
    resets: ResetBudget,
    accepting: bool,
    /// The OS's on a socket and a seed's on the emulated network, so a run of a seed repeats;
    /// TLS draws its own from the OS in both.
    random: Random,
}

/// A client's first validated `Initial` of a handshake, of any offset: whose it is, and the
/// handshake data it carries from its offset.
#[derive(Debug)]
struct FirstPacket {
    key: PendingKey,
    local: Option<IpAddr>,
    offset: u32,
    data: Bytes,
}

impl ServerSide {
    /// The draws of a new connection ID at most: each of 63 random bits hits one of the at most
    /// `u32::MAX` that live packet sessions and handshakes hold at odds below 2^-31, so all 16 at
    /// odds below 2^-496.
    const ID_DRAWS: u32 = 16;

    pub(crate) fn new(
        tls: Arc<rustls::ServerConfig>,
        reset_key: ResetKey,
        token_secret: &Secret<32>,
        admission: AdmissionSetup,
        patience: Duration,
        random: Random,
    ) -> Self {
        Self {
            tls,
            token_key: TokenKey::new(token_secret.as_bytes()),
            used: UsedTokens::default(),
            reset_key,
            admission: Admission::new(admission),
            patience,
            pending: PendingHandshakes::default(),
            resets: ResetBudget::new(),
            accepting: false,
            random,
        }
    }

    /// Takes the pending handshake of `key` out, and frees its connection ID.
    fn drop_pending(&mut self, key: PendingKey) {
        if let Some(pending) = self.pending.take(key) {
            self.admission.release(pending.connection_id());
        }
    }

    /// Starts the handshake of a client's validated `first` packet at `now`, which its address's
    /// admission let in.
    fn start(&mut self, now: Instant, first: FirstPacket, out: &mut Establishing) {
        let FirstPacket {
            key,
            local,
            offset,
            data,
        } = first;
        let connection_id = self.connection_id();
        let random = &mut self.random;
        let token_key = &self.token_key;
        let tokens = core::array::from_fn::<_, TOKENS, _>(|_| {
            let nonce = u64::from_be_bytes(random.array());
            token_key.mint(
                TokenKind::Next,
                key.from.ip(),
                [0; ID_LEN],
                nonce,
                now + NEXT_LIFETIME,
            )
        });
        let params = ServerParams {
            id: connection_id,
            reset_token: self.reset_key.token(connection_id),
            tokens,
        };
        let Ok(tls) = ServerConnection::new(Arc::clone(&self.tls), Version::V1, params.encode())
        else {
            return;
        };
        let mut pending = PendingHandshake::new(PendingStart {
            key,
            local,
            tls: Connection::Server(tls),
            connection_id,
            gives_up: now + self.patience,
        });
        if pending.take_initial(now, offset, &data, out) == PendingStep::Ended {
            return;
        }
        self.admission.hold(connection_id, key.from.ip());
        self.pending.insert(pending);
    }

    /// A random connection ID no live packet session or pending handshake holds, of at most
    /// `ID_DRAWS` draws.
    fn connection_id(&mut self) -> ConnectionId {
        for _ in 0..Self::ID_DRAWS {
            let id = ConnectionId::from_random(self.random.array());
            if !self.admission.holds(id) {
                return id;
            }
        }
        unreachable!(
            "{} draws of a connection ID each hit a held one, at odds below 2^-496",
            Self::ID_DRAWS
        );
    }

    fn send(out: &mut Establishing, to: SocketAddr, from_ip: Option<IpAddr>, datagram: Bytes) {
        out.outbound.push(Outbound {
            to,
            from_ip,
            datagram,
        });
    }
}

impl Establish for ServerSide {
    fn receive(&mut self, now: Instant, datagram: Datagram, out: &mut Establishing) -> ReadCost {
        let Datagram {
            from,
            local,
            payload,
        } = datagram;
        let len = payload.len();
        let Some(packet) = HandshakePacket::read(payload) else {
            return ReadCost::Light;
        };
        match packet {
            HandshakePacket::Initial {
                id,
                token,
                offset,
                data,
            } => {
                // A client pads each of its `Initial`s, so an answer to one is never larger than
                // it, whatever address it names (RFC 9000 §14.1).
                if len < PADDED_INITIAL {
                    return ReadCost::Light;
                }
                let key = PendingKey { from, id };
                let later = self
                    .pending
                    .edit(key, |pending| pending.take_initial(now, offset, &data, out));
                if let Some(step) = later {
                    if step == PendingStep::Ended {
                        self.drop_pending(key);
                    }
                    return ReadCost::Light;
                }
                if !self.accepting {
                    Self::send(out, from, local, handshake_packet::refuse(id));
                    return ReadCost::Light;
                }
                let checked =
                    token.and_then(|token| self.token_key.check(&token, from.ip(), id, now));
                let validated = match checked {
                    Some(token) if token.kind == TokenKind::Retry => true,
                    Some(token) => self.used.take(token.nonce, token.expires, now),
                    None => false,
                };
                if !validated {
                    let token = self.token_key.mint(
                        TokenKind::Retry,
                        from.ip(),
                        id,
                        0,
                        now + RETRY_LIFETIME,
                    );
                    Self::send(out, from, local, handshake_packet::retry(id, &token));
                    return ReadCost::Light;
                }
                if self.pending.len() >= MAX_PENDING || !self.admission.admit(from.ip(), now) {
                    Self::send(out, from, local, handshake_packet::refuse(id));
                    return ReadCost::Light;
                }
                self.start(
                    now,
                    FirstPacket {
                        key,
                        local,
                        offset,
                        data,
                    },
                    out,
                );
                return ReadCost::Handshake;
            }
            HandshakePacket::Handshake {
                id,
                number,
                datagram,
            } => {
                let key = PendingKey { from, id };
                let step = self
                    .pending
                    .edit(key, |pending| pending.take_handshake(number, datagram, out));
                match step {
                    Some(PendingStep::Ended) => self.drop_pending(key),
                    Some(PendingStep::Finished) => {
                        let pending = self
                            .pending
                            .take(key)
                            .expect("the handshake that finished is pending");
                        // The packet session keeps the connection ID, and its count, from its
                        // handshake.
                        if let Err(connection_id) = pending.finish(out) {
                            self.admission.release(connection_id);
                        }
                    }
                    Some(PendingStep::Going) | None => {}
                }
            }
            HandshakePacket::Alert { id, .. } => self.drop_pending(PendingKey { from, id }),
            HandshakePacket::Retry { .. } | HandshakePacket::Refuse { .. } => {}
        }
        ReadCost::Light
    }

    /// Sends each pending flight again at its timer, and drops a handshake that waited longer
    /// than its patience.
    fn poll(&mut self, now: Instant, out: &mut Establishing) {
        while let Some(key) = self.pending.due(now) {
            let step = self
                .pending
                .edit(key, |pending| pending.fire(now, out))
                .expect("a due timer's handshake is pending");
            if step == PendingStep::Ended {
                self.drop_pending(key);
            }
        }
    }

    fn next_deadline(&self) -> Option<Instant> {
        self.pending.next_deadline()
    }

    /// A packet session left: its ID and its address's count go.
    fn ended(&mut self, route: &EstablishedRoute) {
        match route {
            EstablishedRoute::ById(id) => self.admission.release(*id),
            EstablishedRoute::Client { .. } | EstablishedRoute::ByAddress => {
                unreachable!("a server's packet session is routed by its connection ID")
            }
        }
    }

    /// Refuses each pending handshake, as it refuses a new one from now.
    fn abandon(&mut self, out: &mut Establishing) {
        self.accepting = false;
        for pending in self.pending.drain() {
            pending.refuse(out);
            self.admission.release(pending.connection_id());
        }
    }
}

impl ServerEstablish for ServerSide {
    fn accept(&mut self) {
        self.accepting = true;
    }

    /// Takes a packet session datagram whose connection ID no packet session holds: one of a
    /// pending handshake's ID goes to that handshake, for its packet session; any other gets a
    /// stateless reset of that ID's token, shorter than the datagram, which a datagram of
    /// `MIN_RESET_LEN` bytes or less gets none of, as RFC 9000 §5.2 resets only a packet no
    /// connection can claim.
    fn unknown(&mut self, now: Instant, received: &Datagram, out: &mut Establishing) {
        let Datagram {
            from,
            local,
            payload,
        } = received;
        let datagram: &[u8] = payload;
        let Some(id) = datagram
            .first_chunk()
            .and_then(|bytes| ConnectionId::from_bytes(*bytes))
        else {
            return;
        };
        if let Some(key) = self.pending.key_of(id) {
            self.pending
                .edit(key, |pending| pending.hold_early(received))
                .expect("a pending ID's handshake is pending");
            return;
        }
        if datagram.len() <= MIN_RESET_LEN || !self.resets.take(now) {
            return;
        }
        let len = (datagram.len() - 1).min(MAX_RESET_LEN);
        let token = self.reset_key.token(id);
        let mut reset = vec![0; len];
        self.random.fill(&mut reset[..len - token.len()]);
        reset[0] &= 0x7f;
        reset[len - token.len()..].copy_from_slice(&token);
        Self::send(out, *from, *local, Bytes::from(reset));
    }

    /// A server routes its clients' datagrams by the connection ID it gave each, so a client
    /// moves, and its new path is checked.
    fn path_check(&mut self) -> Option<&mut dyn PathCheck> {
        Some(self)
    }
}

impl PathCheck for ServerSide {
    fn challenge(&mut self) -> [u8; 8] {
        self.random.array()
    }
}
