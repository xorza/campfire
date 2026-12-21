use core::net::SocketAddr;
use core::num::NonZeroU32;
use core::time::Duration;
use std::sync::Arc;

use bytes::{Bytes, BytesMut};
use campfire_common::Secret;
use campfire_net_core::Instant;
use campfire_net_packets::{
    ClientEstablish, ConnectionId, Datagram, Establish, Established, EstablishedRoute,
    Establishing, Outbound, Protection, ReadCost, ServerEstablish,
};
use campfire_net_payload::UnlinkReason;
use campfire_random::Random;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::aws_lc_rs::cipher_suite::{
    TLS13_AES_128_GCM_SHA256, TLS13_CHACHA20_POLY1305_SHA256,
};
use rustls::crypto::{self, CryptoProvider, aws_lc_rs};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::quic::{ClientConnection, Connection, KeyChange, Version};
use rustls::sign::SingleCertAndKey;
use rustls::version::TLS13;
use rustls::{DigitallySignedStruct, SignatureScheme, SupportedCipherSuite};

use crate::admission_setup::AdmissionSetup;
use crate::certificate_chain::CertificateChain;
use crate::certificate_error::CertificateError;
use crate::crypto_stream::CryptoSend;
use crate::handshake_packet::{self, HandshakePacket, ID_LEN, INITIAL_DATA, Padding};
use crate::pinned_key_verifier::PinnedKeyVerifier;
use crate::secure_establishment::client_side::ClientSide;
use crate::secure_establishment::handshake_transport::{HandshakeTransport, KeyEpoch};
use crate::secure_establishment::reset_budget::RESETS_PER_SECOND;
use crate::secure_establishment::server_side::ServerSide;
use crate::server_identity::ServerIdentity;
use crate::server_secret::ServerSecret;
use crate::server_trust::ServerTrust;
use crate::tls_provider;
use crate::transport_params;

const ALPN: &[u8] = b"campfire-test";

/// How long a test's handshakes wait for their peer.
const PATIENCE: Duration = Duration::from_secs(5);

const SELF_SIGNED: &[u8] = include_bytes!("../fixtures/self_signed.der");
const SELF_SIGNED_KEY: &[u8] = include_bytes!("../fixtures/self_signed_key.der");

/// RFC 8410 §10.3's Ed25519 private key, which signs for no P-256 certificate.
const ED25519_KEY: [u8; 48] = [
    0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
    0xd4, 0xee, 0x72, 0xdb, 0xf9, 0x13, 0x58, 0x4a, 0xd5, 0xb6, 0xd8, 0xf1, 0xf7, 0x69, 0xf8, 0xad,
    0x3a, 0xfe, 0x7c, 0x28, 0xcb, 0xf1, 0xd4, 0xfb, 0xe0, 0x97, 0xa8, 0x8f, 0x44, 0x75, 0x58, 0x42,
];

fn address(last: u8, port: u16) -> SocketAddr {
    SocketAddr::from(([10, 0, 0, last], port))
}

fn identity() -> ServerIdentity {
    ServerIdentity::raw_key(ServerSecret::new(Secret::new([7; 32])))
}

fn pinned() -> ServerTrust {
    ServerTrust::pinned(identity().tls_key().unwrap())
}

fn roomy() -> AdmissionSetup {
    AdmissionSetup::new(
        NonZeroU32::new(8).unwrap(),
        NonZeroU32::MAX,
        Duration::from_secs(1),
    )
}

/// The connection ID a client's packet session prefixes its datagrams with.
fn prefix(established: &Established) -> ConnectionId {
    match established.route {
        EstablishedRoute::Client { prefix, .. } => prefix,
        ref route => panic!("a client's packet session is routed as one: {route:?}"),
    }
}

fn at(millis: u64) -> Instant {
    Instant::from_millis(millis)
}

/// What a handshake packet is, by its first byte; a packet session's datagram has no type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Initial,
    Retry,
    Handshake,
    Refuse,
    Alert,
    PacketSession,
}

fn kind(datagram: &[u8]) -> Kind {
    match datagram[0] {
        byte if byte & 0x80 == 0 => Kind::PacketSession,
        byte => [
            Kind::Initial,
            Kind::Retry,
            Kind::Handshake,
            Kind::Refuse,
            Kind::Alert,
        ][usize::from((byte >> 4) & 0x07)],
    }
}

/// A client's establishment and a server's, whose datagrams cross in memory, each logged by its
/// kind, and each dropped while its direction's drop count lasts.
#[derive(Debug)]
struct Exchange {
    client: ClientSide,
    server: ServerSide,
    client_address: SocketAddr,
    server_address: SocketAddr,
    client_out: Establishing,
    server_out: Establishing,
    sent: [Vec<Kind>; 2],
    /// Each datagram of each direction, client's first.
    datagrams: [Vec<Bytes>; 2],
    /// The datagrams to drop of each direction, client's first, by their index in it.
    drop: [Vec<usize>; 2],
}

impl Exchange {
    fn new(trust: &ServerTrust, identity: &ServerIdentity, admission: AdmissionSetup) -> Self {
        Self::with_client(
            ClientSide::new(
                trust.tls_config(ALPN),
                trust.name(),
                PATIENCE,
                Random::seeded(1),
            ),
            identity,
            admission,
        )
    }

    fn with_client(
        client: ClientSide,
        identity: &ServerIdentity,
        admission: AdmissionSetup,
    ) -> Self {
        let mut server = ServerSide::new(
            identity.tls_config(ALPN),
            identity.reset_key(),
            &Secret::new([3; 32]),
            admission,
            PATIENCE,
            Random::seeded(2),
        );
        server.accept();
        Self {
            client,
            server,
            client_address: address(2, 5000),
            server_address: address(1, 443),
            client_out: Establishing::default(),
            server_out: Establishing::default(),
            sent: [Vec::new(), Vec::new()],
            datagrams: [Vec::new(), Vec::new()],
            drop: [Vec::new(), Vec::new()],
        }
    }

    fn connect(&mut self, now: Instant) {
        self.client
            .connect(now, self.server_address, &mut self.client_out);
    }

    /// Delivers each datagram both sides send at `now`, until neither sends: what each
    /// established.
    fn run(&mut self, now: Instant) -> [Vec<Established>; 2] {
        let mut established = [Vec::new(), Vec::new()];
        loop {
            let from_client = core::mem::take(&mut self.client_out.outbound);
            let from_server = core::mem::take(&mut self.server_out.outbound);
            established[0].append(&mut self.client_out.established);
            established[1].append(&mut self.server_out.established);
            if from_client.is_empty() && from_server.is_empty() {
                return established;
            }
            for Outbound { to, datagram, .. } in from_client {
                assert_eq!(to, self.server_address);
                if self.log(0, &datagram) {
                    self.server.receive(
                        now,
                        Datagram {
                            from: self.client_address,
                            local: None,
                            payload: BytesMut::from(&*datagram),
                        },
                        &mut self.server_out,
                    );
                }
            }
            for Outbound { to, datagram, .. } in from_server {
                assert_eq!(to, self.client_address);
                if self.log(1, &datagram) {
                    self.client.receive(
                        now,
                        Datagram {
                            from: self.server_address,
                            local: None,
                            payload: BytesMut::from(&*datagram),
                        },
                        &mut self.client_out,
                    );
                }
            }
        }
    }

    /// Logs `datagram` of direction `side`: whether it goes through.
    fn log(&mut self, side: usize, datagram: &Bytes) -> bool {
        let index = self.sent[side].len();
        self.sent[side].push(kind(datagram));
        self.datagrams[side].push(datagram.clone());
        !self.drop[side].contains(&index)
    }

    fn poll(&mut self, now: Instant) {
        self.client.poll(now, &mut self.client_out);
        self.server.poll(now, &mut self.server_out);
    }

    /// Gives the server `datagram` from `from` at `now`, past the log: what the read cost, and
    /// the kinds of what the server sent for it, which it takes.
    fn give_server(&mut self, now: Instant, from: SocketAddr, datagram: &[u8]) -> Answer {
        let cost = self.server.receive(
            now,
            Datagram {
                from,
                local: None,
                payload: BytesMut::from(datagram),
            },
            &mut self.server_out,
        );
        Answer {
            cost,
            kinds: self.take_server_kinds(),
        }
    }

    /// The kinds of what the server has to send, which it takes.
    fn take_server_kinds(&mut self) -> Vec<Kind> {
        let sent = core::mem::take(&mut self.server_out.outbound);
        sent.iter().map(|sent| kind(&sent.datagram)).collect()
    }
}

/// What a server did with one datagram.
#[derive(Debug, PartialEq, Eq)]
struct Answer {
    cost: ReadCost,
    kinds: Vec<Kind>,
}

impl Answer {
    /// The answer of a server that started a handshake and waits for more of its hello.
    const STARTED: Self = Self {
        cost: ReadCost::Handshake,
        kinds: Vec::new(),
    };

    /// The answer of a server that sent a Retry and kept nothing.
    fn retry() -> Self {
        Self {
            cost: ReadCost::Light,
            kinds: vec![Kind::Retry],
        }
    }
}

/// A client's first handshake sends its hello in two `Initial`s, as its post-quantum key share
/// makes it, and each takes a Retry; the client sends both again with the first Retry's token;
/// the server's flight is its `ServerHello`, in two `Initial`s as its post-quantum share makes
/// it, and one sealed packet; the client's end is one more. Both
/// ends then hold a sealed packet session: the client starts its datagrams with the server's ID and
/// knows the reset token of it, the server routes by that ID, and both read one binding.
#[test]
fn a_first_handshake_takes_a_retry_then_seals_a_packet_session_both_ends_bind() {
    let mut exchange = Exchange::new(&pinned(), &identity(), roomy());
    exchange.connect(at(0));
    let [client, server] = exchange.run(at(0));
    assert_eq!(
        exchange.sent,
        [
            vec![
                Kind::Initial,
                Kind::Initial,
                Kind::Initial,
                Kind::Initial,
                Kind::Handshake
            ],
            vec![
                Kind::Retry,
                Kind::Retry,
                Kind::Initial,
                Kind::Initial,
                Kind::Handshake
            ],
        ]
    );
    let [client] = &*client else {
        panic!("the client holds one packet session: {client:?}");
    };
    let [server] = &*server else {
        panic!("the server holds one packet session: {server:?}");
    };
    let EstablishedRoute::ById(id) = server.route else {
        panic!(
            "a server's packet session is routed by its ID: {:?}",
            server.route
        );
    };
    assert_eq!(
        client.route,
        EstablishedRoute::Client {
            prefix: id,
            reset_token: Secret::new(identity().reset_key().token(id)),
        }
    );
    assert_eq!(client.peer, exchange.server_address);
    assert_eq!(server.peer, exchange.client_address);
    assert!(matches!(client.protection, Protection::Sealed(_)));
    assert!(client.binding.is_some());
    assert_eq!(client.binding, server.binding);
    assert_eq!(exchange.client.next_deadline(), Some(at(0) + PATIENCE));
    assert_eq!(exchange.server.next_deadline(), None);
}

/// The next handshake carries a token of the last one, which skips the Retry. The same token in
/// an `Initial` of another handshake is spent, and takes a Retry; a token not spent yet takes one
/// from another address, and starts a handshake from its own. A Retry's token names its
/// handshake, and no log takes it: its `Initial`, replayed after its handshake ended, starts that
/// handshake again from its address while the token lasts, 10 s, and takes a Retry past them, or
/// from another address at once.
#[test]
fn a_token_of_the_last_handshake_skips_the_retry_once() {
    let mut exchange = Exchange::new(&pinned(), &identity(), roomy());
    exchange.connect(at(0));
    exchange.run(at(0));
    exchange.sent = [Vec::new(), Vec::new()];
    exchange.connect(at(10));
    let initial = exchange.client_out.outbound[0].datagram.clone();
    let [client, server] = exchange.run(at(10));
    assert_eq!([client.len(), server.len()], [1, 1]);
    assert_eq!(
        exchange.sent[1],
        [Kind::Initial, Kind::Initial, Kind::Handshake]
    );

    let mut replayed = BytesMut::from(&*initial);
    replayed[2] ^= 1;
    exchange.server.receive(
        at(20),
        Datagram {
            from: exchange.client_address,
            local: None,
            payload: replayed,
        },
        &mut exchange.server_out,
    );
    assert_eq!(exchange.take_server_kinds(), [Kind::Retry]);

    let (own, other) = (exchange.client_address, address(3, 5000));
    exchange.connect(at(30));
    let unspent = core::mem::take(&mut exchange.client_out.outbound)[0]
        .datagram
        .clone();
    assert_eq!(
        exchange.give_server(at(30), other, &unspent),
        Answer::retry()
    );
    assert_eq!(exchange.give_server(at(30), own, &unspent), Answer::STARTED);

    // The first handshake's hello with its Retry's token, minted at 0, which lasts to 10 s. A
    // handshake it starts waits for the rest of its hello to its patience's end, and takes the
    // same `Initial` as its own until then.
    let retried = exchange.datagrams[0][2].clone();
    assert_eq!(
        exchange.give_server(at(40), other, &retried),
        Answer::retry()
    );
    assert_eq!(exchange.give_server(at(40), own, &retried), Answer::STARTED);
    let waiting = Answer {
        cost: ReadCost::Light,
        kinds: Vec::new(),
    };
    assert_eq!(exchange.give_server(at(50), own, &retried), waiting);
    // An abandon drops what is pending, the handshake of each of the two tokens.
    let restart = |exchange: &mut Exchange| {
        exchange.server.abandon(&mut exchange.server_out);
        exchange.server.accept();
        exchange.take_server_kinds()
    };
    assert_eq!(restart(&mut exchange), [Kind::Refuse; 2]);
    assert_eq!(
        exchange.give_server(at(9_999), own, &retried),
        Answer::STARTED
    );
    assert_eq!(restart(&mut exchange), [Kind::Refuse]);
    assert_eq!(
        exchange.give_server(at(10_000), own, &retried),
        Answer::retry()
    );
}

/// A client that pins another key refuses the server with `access_denied`: it fails as a wrong
/// server key, its alert drops the server's handshake, and neither holds a packet session.
#[test]
fn a_wrong_pin_refuses_the_server_by_access_denied() {
    let other = ServerIdentity::raw_key(ServerSecret::new(Secret::new([8; 32])));
    let mut exchange = Exchange::new(
        &ServerTrust::pinned(other.tls_key().unwrap()),
        &identity(),
        roomy(),
    );
    exchange.connect(at(0));
    let [client, server] = exchange.run(at(0));
    assert!(client.is_empty() && server.is_empty());
    assert_eq!(exchange.sent[0].last(), Some(&Kind::Alert));
    assert_eq!(exchange.client_out.failed, Some(UnlinkReason::WrongTlsKey));
    assert_eq!(exchange.server.next_deadline(), None);
}

/// A certificate no root signed is refused as a wrong TLS key by a WebPKI client, which sends
/// `unknown_ca`. A chain needs a certificate and its own key, and names why it refuses another.
#[test]
fn a_certificate_no_root_signed_is_refused_as_a_wrong_tls_key() {
    let chain =
        |certificates: Vec<Vec<u8>>, key: &[u8]| CertificateChain::new(certificates, key.to_vec());
    assert!(matches!(
        chain(Vec::new(), SELF_SIGNED_KEY),
        Err(CertificateError::Empty)
    ));
    assert!(matches!(
        chain(vec![SELF_SIGNED.to_vec()], &[1, 2, 3]),
        Err(CertificateError::KeyFormat)
    ));
    assert!(matches!(
        chain(vec![SELF_SIGNED.to_vec()], &ED25519_KEY),
        Err(CertificateError::Key(_))
    ));
    let identity = ServerIdentity::certificate(
        ServerSecret::new(Secret::new([7; 32])),
        chain(vec![SELF_SIGNED.to_vec()], SELF_SIGNED_KEY).unwrap(),
    );
    assert_eq!(identity.tls_key(), None);
    let trust = ServerTrust::web_pki("localhost").unwrap();
    assert_eq!(trust.pinned_key(), None);
    let mut exchange = Exchange::new(&trust, &identity, roomy());
    exchange.connect(at(0));
    let [client, _] = exchange.run(at(0));
    assert!(client.is_empty());
    assert_eq!(exchange.client_out.failed, Some(UnlinkReason::WrongTlsKey));
    assert_eq!(
        ServerTrust::web_pki("not a name!").unwrap_err().name,
        "not a name!"
    );
}

/// A server that does not accept refuses each handshake, each `Initial` of its hello before its
/// Retry.
#[test]
fn a_server_that_does_not_accept_refuses() {
    let mut exchange = Exchange::new(&pinned(), &identity(), roomy());
    exchange.server.abandon(&mut exchange.server_out);
    exchange.connect(at(0));
    exchange.run(at(0));
    assert_eq!(exchange.sent[1], [Kind::Refuse, Kind::Refuse]);
    assert_eq!(exchange.client_out.failed, Some(UnlinkReason::Refused));
}

/// An address that holds as many live packet sessions as its admission lets is refused another,
/// and so is any address once the server holds as many as it lets in all: after its Retry and
/// before its handshake costs a signature; once the packet session left, it takes one again. The
/// bucket refills in 1 ms, so only the live packet session refuses.
#[test]
fn a_connection_past_its_admission_is_refused() {
    let refill = Duration::from_millis(1);
    let one_each = AdmissionSetup::new(NonZeroU32::MIN, NonZeroU32::MAX, refill);
    let one_in_all = AdmissionSetup::new(NonZeroU32::MAX, NonZeroU32::MIN, refill);
    // A second client from the same IP, its own port; and one of another address.
    for (setup, second_address) in [(one_each, address(2, 5001)), (one_in_all, address(3, 5000))] {
        let mut exchange = Exchange::new(&pinned(), &identity(), setup);
        exchange.connect(at(0));
        let [_, server] = exchange.run(at(0));
        assert_eq!(server.len(), 1);
        let mut second = Exchange::with_client(
            ClientSide::new(
                pinned().tls_config(ALPN),
                pinned().name(),
                PATIENCE,
                Random::seeded(5),
            ),
            &identity(),
            setup,
        );
        core::mem::swap(&mut second.server, &mut exchange.server);
        second.client_address = second_address;
        second.connect(at(10));
        second.run(at(10));
        assert_eq!(
            second.sent[1],
            [Kind::Retry, Kind::Retry, Kind::Refuse, Kind::Refuse]
        );
        assert_eq!(second.client_out.failed, Some(UnlinkReason::Refused));
        // The first packet session left: the second takes one again.
        second.server.ended(&server[0].route);
        second.client_out.failed = None;
        second.sent = [Vec::new(), Vec::new()];
        second.connect(at(20));
        let [client, _] = second.run(at(20));
        assert_eq!(client.len(), 1);
    }
}

/// A datagram whose connection ID no packet session holds gets a stateless reset of that ID's
/// token, a byte shorter and a packet session's first bit; one of 21 bytes or less gets none.
#[test]
fn an_unknown_connection_id_gets_a_reset_of_its_token() {
    let mut exchange = Exchange::new(&pinned(), &identity(), roomy());
    let id = ConnectionId::from_random([0, 0, 0, 0, 0, 0, 0, 7]);
    let mut unknown = id.to_bytes().to_vec();
    unknown.resize(40, 0x55);
    exchange.server.unknown(
        at(0),
        &Datagram {
            from: exchange.client_address,
            local: None,
            payload: BytesMut::from(&*unknown),
        },
        &mut exchange.server_out,
    );
    let [reset] = &*exchange.server_out.outbound else {
        panic!("one reset answers the datagram");
    };
    assert_eq!(reset.datagram.len(), 39);
    assert_eq!(reset.datagram[0] & 0x80, 0);
    assert_eq!(reset.datagram[23..], identity().reset_key().token(id));
    exchange.server_out.outbound.clear();
    exchange.server.unknown(
        at(0),
        &Datagram {
            from: exchange.client_address,
            local: None,
            payload: BytesMut::from(&unknown[..21]),
        },
        &mut exchange.server_out,
    );
    assert!(exchange.server_out.outbound.is_empty());

    // The resets of one second stop at `RESETS_PER_SECOND`, the first of them already sent at
    // 0 ms; the next second sends again.
    let resets = |exchange: &mut Exchange, ms, count| {
        exchange.server_out.outbound.clear();
        for _ in 0..count {
            exchange.server.unknown(
                at(ms),
                &Datagram {
                    from: exchange.client_address,
                    local: None,
                    payload: BytesMut::from(&*unknown),
                },
                &mut exchange.server_out,
            );
        }
        exchange.server_out.outbound.len()
    };
    let limit = usize::try_from(RESETS_PER_SECOND).unwrap();
    assert_eq!(resets(&mut exchange, 500, limit), limit - 1);
    assert_eq!(resets(&mut exchange, 999, 1), 0);
    assert_eq!(resets(&mut exchange, 1_000, 1), 1);
}

/// A sealed datagram of a pending handshake's connection ID, as a link's jitter brings the
/// client's first before its handshake's end, gets no reset: the handshake holds the first 8, in
/// the order they came, and its packet session takes them as the client's end arrives.
#[test]
fn a_pending_handshake_holds_its_early_datagrams() {
    let mut exchange = Exchange::new(&pinned(), &identity(), roomy());
    // The client's end, its fifth datagram, past its hello's two `Initial`s twice, waits.
    exchange.drop = [vec![4], Vec::new()];
    exchange.connect(at(0));
    let [client, server] = exchange.run(at(0));
    assert!(server.is_empty(), "the server waits for the client's end");
    let id = prefix(&client[0]);
    let from = exchange.client_address;
    for fill in 0..9 {
        let mut early = id.to_bytes().to_vec();
        early.resize(40, fill);
        let payload = BytesMut::from(&*early);
        exchange.server.unknown(
            at(1),
            &Datagram {
                from,
                local: None,
                payload,
            },
            &mut exchange.server_out,
        );
    }
    assert!(exchange.server_out.outbound.is_empty(), "no reset");
    let end = BytesMut::from(&*exchange.datagrams[0][4]);
    exchange.server.receive(
        at(2),
        Datagram {
            from,
            local: None,
            payload: end,
        },
        &mut exchange.server_out,
    );
    let [server] = &*exchange.server_out.established else {
        panic!("the client's end establishes the server's packet session");
    };
    assert_eq!(server.route, EstablishedRoute::ById(id));
    let fills: Vec<u8> = server.early.iter().map(|early| early.payload[39]).collect();
    assert_eq!(fills, [0, 1, 2, 3, 4, 5, 6, 7]);
}

/// A lost hello goes again at the handshake's timer, 999 ms, and a lost end of the client's
/// goes again when the server sends its flight again at its own; the packet session then opens.
#[test]
fn lost_handshake_packets_go_again_at_their_timers() {
    let mut exchange = Exchange::new(&pinned(), &identity(), roomy());
    // The hello's two `Initial`s, then the client's end, past its hello twice more.
    exchange.drop = [vec![0, 1, 6], Vec::new()];
    exchange.connect(at(0));
    exchange.run(at(0));
    assert_eq!(exchange.sent[0], [Kind::Initial, Kind::Initial]);
    exchange.poll(at(998));
    assert!(exchange.client_out.outbound.is_empty());
    exchange.poll(at(999));
    let [client, server] = exchange.run(at(999));
    // The client's hello again, its hello with the Retry's token, and its end, dropped.
    assert_eq!(
        exchange.sent[0],
        [
            Kind::Initial,
            Kind::Initial,
            Kind::Initial,
            Kind::Initial,
            Kind::Initial,
            Kind::Initial,
            Kind::Handshake
        ]
    );
    assert_eq!([client.len(), server.len()], [1, 0]);
    exchange.poll(at(999 + 999));
    let [_, server] = exchange.run(at(999 + 999));
    assert_eq!(server.len(), 1);
}

/// A client of a server whose identity is a certificate links when its verifier takes that
/// certificate.
#[test]
fn a_certificate_chain_links_a_client_whose_verifier_takes_it() {
    let identity = ServerIdentity::certificate(
        ServerSecret::new(Secret::new([7; 32])),
        CertificateChain::new(vec![SELF_SIGNED.to_vec()], SELF_SIGNED_KEY.to_vec()).unwrap(),
    );
    let tls = ServerTrust::tls_config_with(tls_provider::get(), Arc::new(AnyCertificate), ALPN);
    let client = ClientSide::new(
        tls,
        ServerTrust::web_pki("localhost").unwrap().name(),
        PATIENCE,
        Random::seeded(1),
    );
    let mut exchange = Exchange::with_client(client, &identity, roomy());
    exchange.connect(at(0));
    let [client, server] = exchange.run(at(0));
    assert_eq!([client.len(), server.len()], [1, 1]);
}

/// A verifier that takes the fixture's certificate whatever its name and date, and checks the
/// handshake's signatures with the crate's provider.
#[derive(Debug)]
struct AnyCertificate;

impl ServerCertVerifier for AnyCertificate {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        assert_eq!(end_entity.as_ref(), SELF_SIGNED);
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        unreachable!("TLS 1.3 alone")
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &tls_provider::get().signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        tls_provider::get()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// A client's first `Initial`, as it is and cut to 1,199 bytes: the server answers the padded one
/// with a Retry, and the short one with nothing, as an answer to it could be larger than it.
#[test]
fn an_initial_under_1200_bytes_gets_no_answer() {
    let mut exchange = Exchange::new(&pinned(), &identity(), roomy());
    exchange.connect(at(0));
    let initial = exchange.client_out.outbound[0].datagram.clone();
    assert_eq!(initial.len(), 1_200);
    let answers = |exchange: &mut Exchange, datagram: &[u8]| {
        exchange.server.receive(
            at(0),
            Datagram {
                from: exchange.client_address,
                local: None,
                payload: BytesMut::from(datagram),
            },
            &mut exchange.server_out,
        );
        core::mem::take(&mut exchange.server_out.outbound)
            .into_iter()
            .map(|outbound| kind(&outbound.datagram))
            .collect::<Vec<_>>()
    };
    assert_eq!(answers(&mut exchange, &initial[..1_199]), []);
    assert_eq!(answers(&mut exchange, &initial), [Kind::Retry]);
}

/// A seeded mutation test of the handshake: 1,024 mutations of each datagram of a handshake
/// reach a server or a client, before the handshake and after it, and none panics. Each comes
/// from an address of its own, which no token names, so the server answers it with no more bytes
/// than it received.
#[test]
fn a_mutated_handshake_datagram_is_refused_or_read() {
    use campfire_net_bytes::internals::Mutations;

    let mut done = Exchange::new(&pinned(), &identity(), roomy());
    done.connect(at(0));
    done.run(at(0));
    let [from_client, from_server] = done.datagrams.clone();
    let mut fresh = Exchange::new(&pinned(), &identity(), roomy());
    fresh.connect(at(0));

    let mut mutations = Mutations::new(0x00a1_1ce5);
    let mut mutated = Vec::new();
    let mut port = 6_000;
    for exchange in [&mut fresh, &mut done] {
        for original in &from_client {
            for _ in 0..1_024 {
                mutations.mutate(original, &mut mutated);
                let _ = HandshakePacket::read(BytesMut::from(&*mutated));
                port += 1;
                exchange.server.receive(
                    at(1),
                    Datagram {
                        from: address(3, port),
                        local: None,
                        payload: BytesMut::from(&*mutated),
                    },
                    &mut exchange.server_out,
                );
                let answered: usize = core::mem::take(&mut exchange.server_out.outbound)
                    .iter()
                    .map(|outbound| outbound.datagram.len())
                    .sum();
                assert!(
                    answered <= mutated.len(),
                    "{answered} bytes answered {} from an unchecked address",
                    mutated.len()
                );
            }
        }
        for original in &from_server {
            for _ in 0..1_024 {
                mutations.mutate(original, &mut mutated);
                let _ = HandshakePacket::read(BytesMut::from(&*mutated));
                exchange.client.receive(
                    at(1),
                    Datagram {
                        from: exchange.server_address,
                        local: None,
                        payload: BytesMut::from(&*mutated),
                    },
                    &mut exchange.client_out,
                );
                exchange.client_out.outbound.clear();
                exchange.client_out.established.clear();
            }
        }
    }
}

/// The packet session's ChaCha20-Poly1305 seal of a handshake opens what it sealed, and no mutation
/// that changed a byte of the header it authenticates, of the payload or of the tag.
#[test]
fn the_seal_refuses_every_changed_datagram() {
    use campfire_net_bytes::internals::Mutations;
    use campfire_net_payload::PacketNumber;

    let mut exchange = Exchange::new(&pinned(), &identity(), roomy());
    exchange.connect(at(0));
    let [mut client, mut server] = exchange.run(at(0));
    let (Protection::Sealed(sealer), Protection::Sealed(opener)) =
        (client.remove(0).protection, server.remove(0).protection)
    else {
        panic!("both ends hold a sealed packet session");
    };
    let header = [0x08, 0x00, 0x05];
    let number = PacketNumber(5);
    let mut sealed = b"a payload".to_vec();
    let tag = sealer.seal(number, &header, &mut sealed);
    sealed.extend_from_slice(&tag);
    let mut original = header.to_vec();
    original.extend_from_slice(&sealed);
    let open = |datagram: &[u8]| {
        let (header, sealed) = datagram.split_at(header.len().min(datagram.len()));
        opener.open(number, header, &mut sealed.to_vec())
    };
    assert_eq!(open(&original), Ok(9));

    let mut mutations = Mutations::new(0x5ea1);
    let mut mutated = Vec::new();
    for _ in 0..4_096 {
        mutations.mutate(&original, &mut mutated);
        if mutated != original {
            assert!(open(&mutated).is_err(), "{mutated:02x?} opened");
        }
    }
}

/// TLS for a client that pins the test's server and offers `suites` alone, in their order.
fn pinned_tls(suites: Vec<SupportedCipherSuite>) -> Arc<rustls::ClientConfig> {
    let provider = CryptoProvider {
        cipher_suites: suites,
        ..aws_lc_rs::default_provider()
    };
    let pin = identity().tls_key().unwrap();
    let verifier = PinnedKeyVerifier::new(&pin, &provider);
    let mut config = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(&[&TLS13])
        .unwrap()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth();
    config.alpn_protocols = vec![ALPN.to_vec()];
    Arc::new(config)
}

/// A server seals with ChaCha20-Poly1305 whatever the client's order of suites. A client that
/// offers none negotiates AES-128-GCM, and ends its own handshake by `handshake_failure`, 40.
#[test]
fn a_server_seals_with_chacha_and_a_client_without_it_fails_its_handshake() {
    let client = |suites| {
        ClientSide::new(
            pinned_tls(suites),
            pinned().name(),
            PATIENCE,
            Random::seeded(1),
        )
    };
    let [chacha, aes] = [TLS13_CHACHA20_POLY1305_SHA256, TLS13_AES_128_GCM_SHA256];
    let mut exchange = Exchange::with_client(client(vec![aes, chacha]), &identity(), roomy());
    exchange.connect(at(0));
    let [client_side, server_side] = exchange.run(at(0));
    assert_eq!([client_side.len(), server_side.len()], [1, 1]);

    let mut exchange = Exchange::with_client(client(vec![aes]), &identity(), roomy());
    exchange.connect(at(0));
    let [client_side, server_side] = exchange.run(at(0));
    assert_eq!([client_side.len(), server_side.len()], [0, 0]);
    assert_eq!(
        exchange.client_out.failed,
        Some(UnlinkReason::Transport { code: 0x100 + 40 })
    );
}

/// A server refuses a handshake that negotiated another suite as its client's end comes, by
/// `handshake_failure`, 40: a client that is no code of this crate, which offers AES-128-GCM
/// alone and checks no suite, takes its handshake as done, and the server opens no packet
/// session and holds nothing of it.
#[test]
fn a_server_refuses_a_handshake_that_negotiated_another_suite() {
    let tls = ClientConnection::new(
        pinned_tls(vec![TLS13_AES_128_GCM_SHA256]),
        Version::V1,
        pinned().name(),
        transport_params::client(),
    );
    let mut tls = Connection::Client(tls.unwrap());
    let mut hello = Vec::new();
    assert!(tls.write_hs(&mut hello).is_none());
    let id = [9; ID_LEN];
    let mut exchange = Exchange::new(&pinned(), &identity(), roomy());
    // Gives the server each datagram, and reads what it answers.
    let mut give = |datagrams: Vec<Bytes>| -> Vec<HandshakePacket> {
        let from = exchange.client_address;
        for datagram in datagrams {
            exchange.server.receive(
                at(0),
                Datagram {
                    from,
                    local: None,
                    payload: BytesMut::from(&*datagram),
                },
                &mut exchange.server_out,
            );
        }
        assert!(exchange.server_out.established.is_empty());
        core::mem::take(&mut exchange.server_out.outbound)
            .iter()
            .map(|sent| HandshakePacket::read(BytesMut::from(&*sent.datagram)).unwrap())
            .collect()
    };
    let initials = |token: Option<&[u8; 33]>| -> Vec<Bytes> {
        let mut send = CryptoSend::default();
        hello
            .chunks(INITIAL_DATA)
            .map(|chunk| {
                let offset = send.take(chunk.len());
                handshake_packet::initial(id, token, offset, chunk, Padding::Padded)
            })
            .collect()
    };
    let Some(HandshakePacket::Retry { token, .. }) = give(initials(None)).pop() else {
        panic!("a first hello takes a Retry");
    };

    let mut transport = HandshakeTransport::new(id, tls);
    let (mut keys, mut end) = (None, Vec::new());
    for packet in give(initials(Some(&token))) {
        match packet {
            HandshakePacket::Initial { offset, data, .. } => {
                transport.read(KeyEpoch::Initial, offset, &data).unwrap();
            }
            HandshakePacket::Handshake {
                number, datagram, ..
            } => {
                let keys = keys.get_or_insert_with(|| {
                    let Some(KeyChange::Handshake { keys }) = transport.write(None, &mut end)
                    else {
                        panic!("the ServerHello gives the handshake's keys");
                    };
                    keys
                });
                let frame =
                    HandshakePacket::open(number, datagram, keys.remote.packet.as_ref()).unwrap();
                transport
                    .read(KeyEpoch::Handshake, frame.offset, &frame.data)
                    .unwrap();
            }
            _ => panic!("a flight is `Initial`s and `Handshake` packets"),
        }
    }
    let change = transport.write(keys.as_ref(), &mut end);
    assert!(matches!(change, Some(KeyChange::OneRtt { .. })));
    assert!(!transport.tls().is_handshaking());
    assert!(!end.is_empty());
    let answers = give(end);
    assert!(matches!(
        &*answers,
        [HandshakePacket::Alert { alert: 40, .. }]
    ));
    assert_eq!(exchange.server.next_deadline(), None);
}

/// A client refuses a handshake that negotiated another suite than ChaCha20-Poly1305, as a
/// server that is no code of this crate picks AES-128-GCM first: it ends by `handshake_failure`,
/// 40, with its own end never sent, and neither side holds a packet session.
#[test]
fn a_client_refuses_a_handshake_that_negotiated_another_suite() {
    let [chacha, aes] = [TLS13_CHACHA20_POLY1305_SHA256, TLS13_AES_128_GCM_SHA256];
    let provider = CryptoProvider {
        cipher_suites: vec![aes, chacha],
        ..aws_lc_rs::default_provider()
    };
    let chain =
        CertificateChain::new(vec![SELF_SIGNED.to_vec()], SELF_SIGNED_KEY.to_vec()).unwrap();
    let mut config = rustls::ServerConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(&[&TLS13])
        .unwrap()
        .with_no_client_auth()
        .with_cert_resolver(Arc::new(SingleCertAndKey::from(chain.certified())));
    config.alpn_protocols = vec![ALPN.to_vec()];
    config.ignore_client_order = true;
    let tls = ServerTrust::tls_config_with(tls_provider::get(), Arc::new(AnyCertificate), ALPN);
    let name = ServerTrust::web_pki("localhost").unwrap().name();
    let client = ClientSide::new(tls, name, PATIENCE, Random::seeded(1));
    let mut exchange = Exchange::with_client(client, &identity(), roomy());
    exchange.server = ServerSide::new(
        Arc::new(config),
        identity().reset_key(),
        &Secret::new([3; 32]),
        roomy(),
        PATIENCE,
        Random::seeded(2),
    );
    exchange.server.accept();
    exchange.connect(at(0));
    let [client, server] = exchange.run(at(0));
    assert_eq!([client.len(), server.len()], [0, 0]);
    let hello = [Kind::Initial; 4];
    assert_eq!(exchange.sent[0][..4], hello);
    assert_eq!(exchange.sent[0][4..], [Kind::Alert]);
    assert_eq!(exchange.datagrams[0][4].last(), Some(&40));
    assert!(
        exchange.sent[1].contains(&Kind::Handshake),
        "the flight went"
    );
    assert_eq!(
        exchange.client_out.failed,
        Some(UnlinkReason::Transport { code: 0x100 + 40 })
    );
    // The alert dropped the server's side.
    assert_eq!(exchange.server.next_deadline(), None);
}

/// A client that abandons its handshake tells its server `user_canceled`, 90, and takes the
/// server's flight no more: it opens no packet session, fails nothing and holds no timer, and
/// the server's side goes at the alert.
#[test]
fn an_abandoned_client_takes_no_flight() {
    let mut exchange = Exchange::new(&pinned(), &identity(), roomy());
    // The server's flight, past its two Retries, waits.
    exchange.drop = [Vec::new(), vec![2, 3, 4]];
    exchange.connect(at(0));
    exchange.run(at(0));
    let flight = [Kind::Initial, Kind::Initial, Kind::Handshake];
    assert_eq!(exchange.sent[1][2..], flight);
    assert_eq!(exchange.server.next_deadline(), Some(at(999)));

    exchange.client.abandon(&mut exchange.client_out);
    for datagram in &exchange.datagrams[1][2..] {
        exchange.client.receive(
            at(1),
            Datagram {
                from: exchange.server_address,
                local: None,
                payload: BytesMut::from(&**datagram),
            },
            &mut exchange.client_out,
        );
    }
    let [alert] = &*exchange.client_out.outbound else {
        panic!("the alert alone goes: {:?}", exchange.client_out.outbound);
    };
    assert_eq!(kind(&alert.datagram), Kind::Alert);
    assert_eq!(alert.datagram.last(), Some(&90));
    assert_eq!(exchange.client_out.failed, None);
    assert_eq!(exchange.client.next_deadline(), None);
    exchange.drop = [Vec::new(), Vec::new()];
    let [client, server] = exchange.run(at(1));
    assert_eq!([client.len(), server.len()], [0, 0]);
    assert_eq!(exchange.server.next_deadline(), None);
}

/// A server that abandons refuses each pending handshake and frees its connection ID: the
/// client's end, when it comes, opens no packet session, a datagram of the ID gets a reset, and
/// the address, which holds one connection at most, starts a handshake once the server accepts
/// again.
#[test]
fn an_abandoned_server_refuses_its_pending_handshakes_and_frees_their_ids() {
    let one_each = AdmissionSetup::new(NonZeroU32::MIN, NonZeroU32::MAX, Duration::from_millis(1));
    let mut exchange = Exchange::new(&pinned(), &identity(), one_each);
    // The client's end, its fifth datagram, waits.
    exchange.drop = [vec![4], Vec::new()];
    exchange.connect(at(0));
    let [client, server] = exchange.run(at(0));
    assert_eq!([client.len(), server.len()], [1, 0]);
    assert_eq!(exchange.server.next_deadline(), Some(at(999)));

    exchange.server.abandon(&mut exchange.server_out);
    let [refuse] = &*exchange.server_out.outbound else {
        panic!("the refusal alone goes: {:?}", exchange.server_out.outbound);
    };
    assert_eq!(kind(&refuse.datagram), Kind::Refuse);
    assert_eq!(refuse.to, exchange.client_address);
    exchange.server_out.outbound.clear();
    assert_eq!(exchange.server.next_deadline(), None);

    let (own, end) = (exchange.client_address, exchange.datagrams[0][4].clone());
    let nothing = Answer {
        cost: ReadCost::Light,
        kinds: Vec::new(),
    };
    assert_eq!(exchange.give_server(at(1), own, &end), nothing);
    assert!(exchange.server_out.established.is_empty());
    let mut sealed = prefix(&client[0]).to_bytes().to_vec();
    sealed.resize(40, 0x55);
    exchange.server.unknown(
        at(1),
        &Datagram {
            from: own,
            local: None,
            payload: BytesMut::from(&*sealed),
        },
        &mut exchange.server_out,
    );
    assert_eq!(exchange.take_server_kinds(), [Kind::PacketSession]);

    exchange.server.accept();
    exchange.drop = [Vec::new(), Vec::new()];
    exchange.connect(at(10));
    let [client, server] = exchange.run(at(10));
    assert_eq!([client.len(), server.len()], [1, 1]);
}

/// A flight's timer starts as the flight is written. A hello whose second `Initial` is lost is
/// whole at the client's resend, 999 ms after the first came, and until then its handshake waits
/// for its patience's end alone; the flight then goes again 999 ms and 2,997 ms after it was
/// written, both within the patience, where a timer from the first `Initial` would send it once.
#[test]
fn a_flight_goes_again_from_when_it_was_written() {
    let mut exchange = Exchange::new(&pinned(), &identity(), roomy());
    // A first handshake, the client's five datagrams, for a token that skips the next Retry.
    exchange.connect(at(0));
    exchange.run(at(0));
    assert_eq!(exchange.sent[0].len(), 5);
    // Of the next, the hello's second `Initial` is lost, and the client's end, which it sends
    // for each of the flight's three datagrams, each time but the last.
    exchange.drop = [vec![6, 9, 10, 11, 12], Vec::new()];
    exchange.connect(at(10));
    exchange.run(at(10));
    assert_eq!(exchange.server.next_deadline(), Some(at(10) + PATIENCE));
    exchange.poll(at(1_009));
    let [client, server] = exchange.run(at(1_009));
    assert_eq!([client.len(), server.len()], [1, 0]);

    let flight = [Kind::Initial, Kind::Initial, Kind::Handshake];
    for (resent, opened) in [(2_008, 0), (4_006, 1)] {
        assert_eq!(exchange.server.next_deadline(), Some(at(resent)));
        exchange.poll(at(resent - 1));
        assert!(exchange.server_out.outbound.is_empty());
        exchange.poll(at(resent));
        let kinds: Vec<Kind> = exchange
            .server_out
            .outbound
            .iter()
            .map(|sent| kind(&sent.datagram))
            .collect();
        assert_eq!(kinds, flight, "{resent}");
        let [_, server] = exchange.run(at(resent));
        assert_eq!(server.len(), opened, "{resent}");
    }
    assert_eq!(exchange.server.next_deadline(), None);
}

/// A hello past three `Initial`s, as a client's long list of protocols makes it, goes as that
/// many `Initial`s: the server starts at the first that comes, of any offset, answers no
/// duplicate before the hello is whole, and answers once TLS read it all, so a handshake whose
/// `Initial`s arrive in reverse order seals its packet session.
#[test]
fn a_hello_past_three_initials_connects_in_any_order() {
    let trust = pinned();
    let mut config = (*trust.tls_config(ALPN)).clone();
    config
        .alpn_protocols
        .extend((0..20_u8).map(|name| vec![b'a' + name; 200]));
    let client = ClientSide::new(Arc::new(config), trust.name(), PATIENCE, Random::seeded(1));
    let mut exchange = Exchange::with_client(client, &identity(), roomy());
    // A first handshake, for a token of the server's that skips the Retry.
    exchange.connect(at(0));
    let [client, server] = exchange.run(at(0));
    assert_eq!([client.len(), server.len()], [1, 1]);

    exchange.connect(at(10));
    let mut initials: Vec<Bytes> = core::mem::take(&mut exchange.client_out.outbound)
        .into_iter()
        .map(|outbound| outbound.datagram)
        .collect();
    assert!(initials.len() > 3, "{} Initials", initials.len());
    assert!(
        initials
            .iter()
            .all(|datagram| kind(datagram) == Kind::Initial)
    );
    initials.reverse();
    let deliver = |exchange: &mut Exchange, datagram: &Bytes| {
        exchange.server.receive(
            at(10),
            Datagram {
                from: exchange.client_address,
                local: None,
                payload: BytesMut::from(&**datagram),
            },
            &mut exchange.server_out,
        );
    };
    // The last piece first, and again: the hello is not whole, so the server sends nothing.
    deliver(&mut exchange, &initials[0]);
    deliver(&mut exchange, &initials[0]);
    for datagram in &initials[1..initials.len() - 1] {
        deliver(&mut exchange, datagram);
    }
    assert!(exchange.server_out.outbound.is_empty());
    // The first piece makes it whole: the flight goes once.
    deliver(&mut exchange, initials.last().unwrap());
    let flight: Vec<Kind> = exchange
        .server_out
        .outbound
        .iter()
        .map(|outbound| kind(&outbound.datagram))
        .collect();
    assert_eq!(flight, [Kind::Initial, Kind::Initial, Kind::Handshake]);
    let [client, server] = exchange.run(at(10));
    assert_eq!([client.len(), server.len()], [1, 1]);
    assert_eq!(client[0].binding, server[0].binding);
}
