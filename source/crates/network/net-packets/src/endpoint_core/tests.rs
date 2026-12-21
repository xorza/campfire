use core::net::Ipv4Addr;
use core::num::NonZeroU64;
use core::time::Duration;

use bytes::BytesMut;
use campfire_math::SplitMix64;
use campfire_net_emulator::LinkModel;
use campfire_net_payload::{OutgoingPayload, PacketSessionQueues, PayloadKind, PayloadToken};

use super::*;
use crate::fixtures::host_links::{CLIENT, HostLinks};
use crate::fixtures::scripted_establishment::{Opens, ScriptedEstablishment};
use crate::header::{Header, PacketType};
use crate::protection::Protection;

/// The MTU of every peer of a test that sizes nothing by it.
const MTU: NonZeroUsize = NonZeroUsize::new(1200).unwrap();

impl EndpointCore<u32> {
    /// A server's endpoint whose packet sessions `establish` makes.
    fn server(establish: ScriptedEstablishment) -> Self {
        let side = EndpointSide::Server {
            establish: Box::new(establish),
        };
        Self::new(PacketSessionSetup::default(), side, None)
    }

    /// A client's endpoint toward address 1, whose packet session `establish` makes.
    fn client(establish: ScriptedEstablishment) -> Self {
        let side = EndpointSide::Client {
            server: address(1),
            establish: Box::new(establish),
        };
        Self::new(PacketSessionSetup::default(), side, None)
    }

    /// One hold's pass at `now` over `datagrams`, each peer's MTU [`MTU`]: what it sends.
    fn pass_over(&mut self, now: Instant, mut datagrams: Vec<Datagram>) -> Vec<Outbound> {
        let mut out = Vec::new();
        self.intake(now, &mut datagrams);
        self.pass(now, &|_| MTU, &mut out);
        out
    }

    /// The key and address of each packet session whose open the host has not heard, which it
    /// then forgets; its other news stays.
    fn take_linked(&mut self) -> Vec<(PeerKey, SocketAddr)> {
        let linked = |news: &News<u32>| match *news {
            News::Linked { key, address, .. } => Some((key, address)),
            News::Ended { .. } => None,
        };
        let keys = self.news.iter().filter_map(linked).collect();
        self.news.retain(|news| linked(news).is_none());
        keys
    }

    /// Carries packet session `key` by `carrier`, as a host's `linked` does.
    fn carry(&mut self, now: Instant, key: PeerKey, carrier: u32) -> Option<UnlinkReason> {
        let opened = OpenedSession {
            core: self,
            now,
            key,
            address: address(0),
            binding: None,
        };
        opened.carry(carrier, &mut PacketSessionQueues::default())
    }

    /// The address of packet session `key`'s peer.
    fn address(&mut self, key: PeerKey) -> Option<SocketAddr> {
        self.peer(key).map(|peer| peer.address)
    }

    /// The smoothed RTT of the path to packet session `key`'s peer.
    fn smoothed_rtt(&mut self, key: PeerKey) -> Option<Duration> {
        self.peer(key)
            .map(|peer| peer.packet_session.path().rtt.smoothed())
    }
}

const ID: ConnectionId = ConnectionId::from_random([0, 0, 0, 0, 0, 0, 0, 7]);

fn address(port: u16) -> SocketAddr {
    SocketAddr::from(([10, 0, 0, 1], port))
}

/// A server's establishment that routes by a connection ID and checks paths, and takes each
/// unknown peer as the packet session of `ID`.
fn routed() -> ScriptedEstablishment {
    ScriptedEstablishment::default()
        .with_route(ID)
        .with_path_check()
}

fn datagram(from: SocketAddr, payload: BytesMut) -> Datagram {
    Datagram {
        from,
        local: None,
        payload,
    }
}

/// A packet session of a client of the test, whose datagrams start with the server's `prefix`.
fn client_session(prefix: Option<ConnectionId>) -> PacketSession {
    PacketSession::new(
        Protection::Plain,
        prefix,
        PacketSessionSetup::default(),
        Instant::from_millis(0),
    )
}

/// One payload of the client's packet session.
fn client_payload(client: &mut PacketSession, now: Instant) -> BytesMut {
    let mut queues = PacketSessionQueues::default();
    let payload = OutgoingPayload::buffer(b"data");
    queues.send(PayloadToken(0), PayloadKind::new(0), payload);
    let mut out = Vec::new();
    client.take_over(&mut queues, now, &mut out);
    out.pop().unwrap().datagram
}

/// A packet session reads its MTU from the pass that opens it, by its peer's address, and its
/// carry's hand-over sizes the payload by it, less the packet session's overhead: a plain server
/// packet session's datagrams carry no prefix and no tag, only a header of at most
/// `Header::MAX_LEN`, so an MTU of 600 holds a payload of `600 − Header::MAX_LEN`, and one of 900
/// one of `900 − Header::MAX_LEN`.
#[test]
fn a_hand_over_sizes_its_payload_by_the_mtu_its_open_read() {
    for mtu in [600, 900] {
        let mut core = EndpointCore::server(routed());
        core.start(Instant::from_millis(0), 9);
        let mut client = client_session(Some(ID));
        let payload = client_payload(&mut client, Instant::from_millis(0));
        core.intake(
            Instant::from_millis(0),
            &mut vec![datagram(address(1), payload)],
        );
        let read = |peer| {
            assert_eq!(peer, address(1));
            NonZeroUsize::new(mtu).unwrap()
        };
        core.pass(Instant::from_millis(0), &read, &mut Vec::new());
        let mut host = HostLinks::new(false);
        core.frame_start(Instant::from_millis(0), &mut host);
        let link = host
            .get(1)
            .expect("the first packet opens a packet session");
        assert_eq!(link.queues.max_payload(), mtu - Header::MAX_LEN);
    }
}

/// A datagram that came before its packet session was established is its first: the session
/// opens with it and reads its payload in the same pass, and its carry hands the host that
/// payload, once: the next frame hands over only what came since.
#[test]
fn a_packet_session_reads_the_datagrams_that_came_before_it() {
    let mut core = EndpointCore::server(routed().with_opens(Opens::AtNextPoll));
    core.start(Instant::from_millis(0), 9);
    let mut client = client_session(Some(ID));
    let payload = client_payload(&mut client, Instant::from_millis(0));
    core.pass_over(Instant::from_millis(0), vec![datagram(address(1), payload)]);
    let mut host = HostLinks::new(false);
    core.frame_start(Instant::from_millis(0), &mut host);
    let opened = |host: &mut HostLinks| -> Vec<Vec<u8>> {
        let queues = &mut host.get_mut(1).unwrap().queues;
        core::iter::from_fn(|| queues.pop_opened())
            .map(|opened| opened.payload.freeze().to_vec())
            .collect()
    };
    assert_eq!(opened(&mut host), [b"data".to_vec()]);
    core.frame_start(Instant::from_millis(0), &mut host);
    assert!(opened(&mut host).is_empty());
    let payload = client_payload(&mut client, Instant::from_millis(10));
    core.pass_over(
        Instant::from_millis(10),
        vec![datagram(address(1), payload)],
    );
    core.frame_start(Instant::from_millis(10), &mut host);
    assert_eq!(opened(&mut host), [b"data".to_vec()]);
}

/// A server that routes by address checks no path: a packet from a new address is a new peer's,
/// which it takes as its first, and the first peer stays where it was, with no challenge sent.
#[test]
fn a_server_routed_by_address_takes_a_new_address_as_a_new_peer_and_challenges_none() {
    let mut core = EndpointCore::server(ScriptedEstablishment::default());
    core.start(Instant::from_millis(0), 9);
    let mut client = client_session(None);
    let mut out = Vec::new();
    let mut linked = Vec::new();
    for (tick, from) in [(0, address(1)), (10, address(2))] {
        let payload = client_payload(&mut client, Instant::from_millis(tick));
        out.append(&mut core.pass_over(Instant::from_millis(tick), vec![datagram(from, payload)]));
        linked.append(&mut core.take_linked());
    }
    let addresses: Vec<SocketAddr> = linked.iter().map(|&(_, address)| address).collect();
    assert_eq!(addresses, [address(1), address(2)]);
    assert_eq!(core.address(linked[0].0), Some(address(1)));
    // Each peer gets the one answer to its first packet, the same bytes; a challenge would be a
    // third datagram, to address 2.
    let sent: Vec<SocketAddr> = out.iter().map(|outbound| outbound.to).collect();
    assert_eq!(sent, [address(1), address(2)]);
    assert_eq!(out[0].datagram, out[1].datagram);
}

/// An establishment gives each packet session a route where it checks paths, and none where it
/// checks none: the endpoint routes by the one or by the address, and a packet session it could
/// route by neither is refused as it opens.
#[test]
#[should_panic(expected = "an endpoint routing ById({}) takes a packet session routed ByAddress")]
fn a_checked_path_needs_a_route() {
    let mut core = EndpointCore::server(ScriptedEstablishment::default().with_path_check());
    core.start(Instant::from_millis(0), 9);
    let mut client = client_session(Some(ID));
    let payload = client_payload(&mut client, Instant::from_millis(0));
    core.pass_over(Instant::from_millis(0), vec![datagram(address(1), payload)]);
}

#[test]
#[should_panic(expected = "an endpoint routing ByAddress({}) takes a packet session routed ById(")]
fn an_unchecked_path_takes_no_route() {
    let mut core = EndpointCore::server(ScriptedEstablishment::default().with_route(ID));
    core.start(Instant::from_millis(0), 9);
    let mut client = client_session(None);
    let payload = client_payload(&mut client, Instant::from_millis(0));
    core.pass_over(Instant::from_millis(0), vec![datagram(address(1), payload)]);
}

/// A peer routed by its ID whose newer packet comes from a new address is checked there: the
/// challenge goes to the candidate, the answer from it moves the peer's address, the host hears
/// the new address at its next frame, once, and the server's next packets go there. The server's first `Ping`, which the peer's packet from the
/// new address acknowledges 10 ms after its send, gave its path an RTT of 10 ms: a candidate at
/// another port of the peer's host keeps it, and one at another host starts from the initial
/// 333 ms.
#[test]
fn a_peer_that_moves_is_checked_at_its_new_address_and_then_followed() {
    let other_host = SocketAddr::from(([10, 0, 0, 2], 1));
    for (candidate, smoothed) in [(address(2), 10), (other_host, 333)] {
        let mut core = EndpointCore::server(routed());
        core.start(Instant::from_millis(0), 9);
        let mut client = client_session(Some(ID));
        let first = client_payload(&mut client, Instant::from_millis(0));
        let mut out = core.pass_over(Instant::from_millis(0), vec![datagram(address(1), first)]);
        let mut host = HostLinks::new(false);
        core.frame_start(Instant::from_millis(0), &mut host);
        let key = core.peers[0].as_ref().unwrap().key;
        assert_eq!(core.address(key), Some(address(1)));
        let ping = BytesMut::from(&*out.pop().unwrap().datagram);
        assert_eq!(
            client.receive(Instant::from_millis(5), ping, Path::Peer, &mut Vec::new()),
            Received::Read { largest: true }
        );

        let moved = client_payload(&mut client, Instant::from_millis(10));
        let mut out = core.pass_over(Instant::from_millis(10), vec![datagram(candidate, moved)]);
        let challenge = out.pop().unwrap();
        assert_eq!(
            challenge.to, candidate,
            "the challenge goes to the candidate"
        );
        assert_eq!(core.address(key), Some(address(1)));
        assert_eq!(core.smoothed_rtt(key), Some(Duration::from_millis(10)));
        // A candidate is no address yet, so the host hears no move of it.
        core.frame_start(Instant::from_millis(10), &mut host);
        assert_eq!(host.get(1).unwrap().moved, []);

        let mut answers = Vec::new();
        let challenge = BytesMut::from(&*challenge.datagram);
        client.receive(
            Instant::from_millis(11),
            challenge,
            Path::Peer,
            &mut answers,
        );
        let answer = answers.pop().unwrap().datagram;
        core.pass_over(Instant::from_millis(12), vec![datagram(candidate, answer)]);
        assert_eq!(
            core.address(key),
            Some(candidate),
            "the answer moved the peer"
        );
        // The host hears the move at its next frame, and once.
        core.frame_start(Instant::from_millis(12), &mut host);
        assert_eq!(host.get(1).unwrap().moved, [candidate]);
        core.frame_start(Instant::from_millis(12), &mut host);
        assert_eq!(host.get(1).unwrap().moved, [candidate]);
        assert_eq!(
            core.smoothed_rtt(key),
            Some(Duration::from_millis(smoothed)),
            "{candidate}"
        );

        host.get_mut(1).unwrap().queues.send(
            PayloadToken(1),
            PayloadKind::new(0),
            OutgoingPayload::buffer(&[]),
        );
        core.frame_end(Instant::from_millis(13), &mut host);
        let mut sealed = Vec::new();
        core.take_outbound(&mut sealed);
        assert_eq!(sealed.pop().unwrap().to, candidate);
    }
}

/// The token a server's resets end in, for the test's client.
const TOKEN: [u8; stateless_reset::TOKEN_LEN] = [9; stateless_reset::TOKEN_LEN];

/// A client's establishment that opens a plain packet session at its connect, whose datagrams
/// start with `ID` and whose server's resets end in `TOKEN`.
fn reset() -> ScriptedEstablishment {
    ScriptedEstablishment::default().with_client_route(ID, TOKEN)
}

/// A datagram from the client's server that ends in the reset token ends its packet session as
/// `Reset`, and its carrier learns it; one a byte shorter than a reset is read as a packet
/// session's.
#[test]
fn a_reset_of_its_token_ends_a_clients_packet_session() {
    let server = address(1);
    let mut core = EndpointCore::client(reset());
    let mut host = HostLinks::new(true);
    host.start();
    core.start(Instant::from_millis(0), CLIENT);
    core.pass_over(Instant::from_millis(0), Vec::new());
    core.frame_start(Instant::from_millis(0), &mut host);
    assert!(host.get(CLIENT).unwrap().linked);
    let reset = |len: usize| {
        let mut payload = BytesMut::zeroed(len - TOKEN.len());
        payload.extend_from_slice(&TOKEN);
        datagram(server, payload)
    };
    core.pass_over(
        Instant::from_millis(1),
        vec![reset(stateless_reset::MIN_LEN - 1)],
    );
    core.frame_start(Instant::from_millis(1), &mut host);
    assert_eq!(host.get(CLIENT).unwrap().ended, None);
    core.pass_over(
        Instant::from_millis(2),
        vec![reset(stateless_reset::MIN_LEN)],
    );
    core.frame_start(Instant::from_millis(2), &mut host);
    assert_eq!(host.get(CLIENT).unwrap().ended, Some(UnlinkReason::Reset));
    assert!(!host.get(CLIENT).unwrap().linked);
}

/// A start seals what its establishment sends and opens nothing: what a connect made opens at
/// the next pass, which reads its MTU, with its first packet. A client that connects again
/// before that pass opens the one packet session of its last connect; one that connects again
/// after it drops the packet session the pass opened and the news of it the host has not heard,
/// so the host hears of the new one alone; and one that stopped before the pass opens none and
/// sends nothing.
#[test]
fn what_a_connect_made_opens_at_the_next_pass() {
    let mut core = EndpointCore::client(ScriptedEstablishment::default());
    core.start(Instant::from_millis(0), CLIENT);
    assert!(core.peers.is_empty());
    assert!(core.outbound.is_empty());
    core.start(Instant::from_millis(0), CLIENT);
    let out = core.pass_over(Instant::from_millis(0), Vec::new());
    assert_eq!(out.len(), 1, "the open's ping");
    assert_eq!(core.news.len(), 1);
    assert_eq!(core.peers.iter().flatten().count(), 1);
    core.start(Instant::from_millis(0), CLIENT);
    assert_eq!(core.news, []);
    core.pass_over(Instant::from_millis(0), Vec::new());
    let live = core.peers.iter().flatten().map(|peer| peer.key);
    assert_eq!(live.collect::<Vec<PeerKey>>(), [core.take_linked()[0].0]);
    assert_eq!(core.news, []);

    let mut core = EndpointCore::client(ScriptedEstablishment::default());
    core.start(Instant::from_millis(0), CLIENT);
    core.stop(Instant::from_millis(0), AppCode::new(30));
    assert!(
        core.pass_over(Instant::from_millis(0), Vec::new())
            .is_empty()
    );
    assert_eq!(core.news, []);
    assert!(core.peers.is_empty());
}

/// A stop leaves nothing to link after it. A connect under way opens no packet session at its
/// next poll, where one left alone does. A packet session whose `Linked` the host did not read
/// closes with the stop's code, which its peer reads, its news goes, and its end keeps no reason
/// for a carry that never comes. A stopped server takes no new peer, and one started again does.
#[test]
fn a_stop_leaves_nothing_to_link_after_it() {
    let slow = |stopped: bool| {
        let establish = ScriptedEstablishment::default().with_opens(Opens::AtNextPoll);
        let mut core = EndpointCore::client(establish);
        core.start(Instant::from_millis(0), 4);
        assert_eq!(core.news, []);
        if stopped {
            core.stop(Instant::from_millis(0), AppCode::new(30));
        }
        let out = core.pass_over(Instant::from_millis(1), Vec::new());
        // A packet session's first packet goes as it opens.
        assert_eq!(out.len(), usize::from(!stopped));
        core.news.pop_front()
    };
    assert!(matches!(slow(false), Some(News::Linked { .. })));
    assert_eq!(slow(true), None);

    let mut core = EndpointCore::server(ScriptedEstablishment::default());
    let mut client = client_session(None);
    let mut first = |core: &mut EndpointCore<u32>, from: SocketAddr| {
        let payload = client_payload(&mut client, Instant::from_millis(0));
        core.pass_over(Instant::from_millis(0), vec![datagram(from, payload)])
    };
    core.start(Instant::from_millis(0), 9);
    // The server's answer to the client's first packet; its `Linked` waits for the host.
    assert_eq!(first(&mut core, address(1)).len(), 1);
    let code = AppCode::new(30);
    core.stop(Instant::from_millis(0), code);
    assert_eq!(core.news, []);
    let mut sealed = Vec::new();
    core.take_outbound(&mut sealed);
    let [close] = &*sealed else {
        panic!("the stop closes the packet session: {sealed:?}");
    };
    assert_eq!(close.to, address(1));
    let mut peer = client_session(None);
    peer.receive(
        Instant::from_millis(0),
        BytesMut::from(&*close.datagram),
        Path::Peer,
        &mut Vec::new(),
    );
    assert_eq!(peer.ended(), Some(UnlinkReason::ClosedByPeer(code)));
    // Stopped, it takes no new peer; the closed packet session ends, with no reason kept.
    first(&mut core, address(2));
    assert_eq!(core.news, []);
    core.pass_over(Instant::from_millis(60_000), Vec::new());
    assert_eq!(core.news, []);
    assert!(core.peers.iter().all(Option::is_none));
    assert!(core.ended_uncarried.is_empty());
    core.start(Instant::from_millis(60_000), 9);
    first(&mut core, address(2));
    assert_eq!(
        core.take_linked(),
        [(core.peers[0].as_ref().unwrap().key, address(2))]
    );
}

/// An IO that failed ends each carried packet session as `SocketFailed`, and the pass ends.
#[test]
fn an_io_failure_ends_each_packet_session_and_the_pass() {
    let carrier = 4_u32;
    let mut core = EndpointCore::client(reset());
    core.start(Instant::from_millis(0), carrier);
    core.pass_over(Instant::from_millis(0), Vec::new());
    assert_eq!(core.take_linked().len(), 1);
    assert!(!core.is_ended());
    core.fail();
    assert!(core.is_ended());
    let ended = News::Ended {
        carrier,
        reason: UnlinkReason::SocketFailed,
    };
    assert_eq!(core.news, [ended]);
    // A frame's pass over the failed IO fails again, and tells the carrier nothing new.
    core.fail();
    assert_eq!(core.news, [ended]);
    // The client's one packet session was its own carrier's to hear of: no carry waits for it.
    assert!(core.ended_uncarried.is_empty());
}

/// A wire between the test's client and the core that loses, delays, reorders and copies each
/// datagram by a seed: 20 % lost, each other one due 10 to 40 ms after its send, and 10 % of
/// those sent twice.
#[derive(Debug)]
struct FaultyWire {
    random: SplitMix64,
    in_flight: Vec<(Instant, SocketAddr, BytesMut)>,
}

impl FaultyWire {
    /// A draw below `bound`, which is above 0.
    fn below(&mut self, bound: u64) -> u64 {
        self.random.below(NonZeroU64::new(bound).unwrap())
    }

    fn send(&mut self, now: Instant, to: SocketAddr, datagram: &[u8]) {
        if self.below(5) == 0 {
            return;
        }
        let copies = if self.below(10) == 0 { 2 } else { 1 };
        for _ in 0..copies {
            let delay = Duration::from_millis(10 + self.below(31));
            self.in_flight
                .push((now + delay, to, BytesMut::from(datagram)));
        }
    }

    /// The datagrams due by `now`, in the order they fall due.
    fn due(&mut self, now: Instant) -> Vec<(SocketAddr, BytesMut)> {
        self.in_flight.sort_by_key(|(due, ..)| *due);
        let split = self.in_flight.partition_point(|(due, ..)| *due <= now);
        self.in_flight
            .drain(..split)
            .map(|(_, to, datagram)| (to, datagram))
            .collect()
    }
}

/// A peer that moves from address 1 to address 2 under loss, delay, reorder and copies, for 32
/// seeds: while its address is still 1, the core sends address 2 nothing but path challenges;
/// the peer's address becomes 2 within 5 s; and once it is 2, the core's payloads go there. The
/// core's payloads to address 1 get no ACK, so its probe timeout stays near 1 s and its three
/// challenges go a second apart (RFC 9000 §8.2); seed 17 loses all three, and its check starts
/// again at the peer's next packet and passes at 3.17 s.
#[test]
fn a_moved_peer_is_checked_under_loss_reorder_and_duplicates() {
    for seed in 0..32 {
        let mut core = EndpointCore::server(routed());
        core.start(Instant::from_millis(0), 9);
        let mut client = client_session(Some(ID));
        let first = client_payload(&mut client, Instant::from_millis(0));
        core.pass_over(Instant::from_millis(0), vec![datagram(address(1), first)]);
        let mut host = HostLinks::new(false);
        core.frame_start(Instant::from_millis(0), &mut host);
        let key = core.peers[0].as_ref().unwrap().key;
        let mut wire = FaultyWire {
            random: SplitMix64::new(seed),
            in_flight: Vec::new(),
        };
        let mut moved_at = None;
        let mut payloads_after_the_move = 0;
        for frame in 1..=500_u64 {
            let now = Instant::from_millis(frame * 10);
            // The client's frame has a payload each time, which goes out while its window of 64
            // has room: with no ACK from the address its server still sends to, its timers'
            // packets alone show where it is.
            let mut transmits = Vec::new();
            let mut queues = PacketSessionQueues::default();
            let payload = OutgoingPayload::buffer(b"data");
            queues.send(PayloadToken(frame), PayloadKind::new(0), payload);
            client.take_over(&mut queues, now, &mut transmits);
            client.poll(now, &mut transmits);
            for transmit in transmits {
                wire.send(now, SERVER, &transmit.datagram);
            }
            let mut to_server = Vec::new();
            let mut to_client = Vec::new();
            for (to, payload) in wire.due(now) {
                if to == SERVER {
                    to_server.push(datagram(address(2), payload));
                } else {
                    to_client.push(payload);
                }
            }
            let mut out = core.pass_over(now, to_server);
            host.get_mut(1).unwrap().queues.send(
                PayloadToken(frame),
                PayloadKind::new(0),
                OutgoingPayload::buffer(&[]),
            );
            core.frame_end(now, &mut host);
            core.take_outbound(&mut out);
            let moved = core.address(key) == Some(address(2));
            for outbound in &out {
                if outbound.to != address(2) {
                    continue;
                }
                let packet_type = Header::read(&outbound.datagram).unwrap().packet_type;
                if moved {
                    payloads_after_the_move += usize::from(packet_type == PacketType::Payload);
                } else {
                    assert_eq!(
                        packet_type,
                        PacketType::PathChallenge,
                        "seed {seed}: only a challenge goes to a candidate"
                    );
                }
                wire.send(now, address(2), &outbound.datagram);
            }
            if moved {
                moved_at.get_or_insert(frame);
            }
            let mut answers = Vec::new();
            for datagram in to_client {
                client.receive(now, datagram, Path::Peer, &mut answers);
            }
            for answer in answers {
                wire.send(now, SERVER, &answer.datagram);
            }
        }
        assert!(moved_at.is_some(), "seed {seed}: the peer never moved");
        assert!(
            payloads_after_the_move > 0,
            "seed {seed}: payloads follow the peer"
        );
    }
}

/// Where the test's client sends: its server.
const SERVER: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 1);

/// A pass polls a packet session only once its timer is due. A client's packet session pings at its
/// open at 0, so its first deadline is the keep-alive at 1 s, before the probe at 1,024 ms: a pass
/// at 999 ms sends nothing, one at 1 s sends the keep-alive, and the next deadline is the
/// keep-alive at 2 s, with one entry left in the timers.
#[test]
fn a_pass_polls_a_packet_session_once_its_timer_is_due() {
    let mut core = EndpointCore::client(reset());
    core.start(Instant::from_millis(0), 4);
    assert_eq!(
        core.pass_over(Instant::from_millis(0), Vec::new()).len(),
        1,
        "the open's ping"
    );
    assert_eq!(core.next_deadline(), Some(Instant::from_millis(1_000)));
    assert!(
        core.pass_over(Instant::from_millis(999), Vec::new())
            .is_empty()
    );
    let keep_alive = core.pass_over(Instant::from_millis(1_000), Vec::new());
    assert_eq!(keep_alive.len(), 1, "the keep-alive");
    assert_eq!(core.next_deadline(), Some(Instant::from_millis(2_000)));
    assert_eq!(core.timers.len(), 1);
}

/// Each entry runs at no earlier a moment than the last, as the frame's thread and the pass's
/// each name their own: a pass named 999 ms after one at 1 s runs at 1 s. An endpoint that drops
/// reads no clock, and closes at the latest moment an entry named: its closing packet session
/// answers for 3 probe timeouts from there, 1 s later after a pass 1 s later.
#[test]
fn an_entry_runs_no_earlier_than_the_last_and_a_drop_closes_at_the_latest() {
    let closing_until = |last: u64, then: Option<u64>| {
        let mut core = EndpointCore::client(reset());
        core.start(Instant::from_millis(0), 4);
        core.pass_over(Instant::from_millis(0), Vec::new());
        core.pass_over(Instant::from_millis(last), Vec::new());
        if let Some(then) = then {
            core.pass_over(Instant::from_millis(then), Vec::new());
        }
        core.close_all();
        assert!(core.is_ended());
        let mut sealed = Vec::new();
        core.take_outbound(&mut sealed);
        assert_eq!(sealed.len(), 1, "the close");
        core.next_deadline().unwrap()
    };
    let at_one = closing_until(1_000, None);
    assert_eq!(closing_until(1_000, Some(999)), at_one);
    assert_eq!(closing_until(2_000, None), at_one + Duration::from_secs(1));
}

/// A server whose IO failed tells its own carrier first, then each carried packet session's; one
/// it opened and the host did not carry yet gives its reason to the carry. A packet session that
/// ends before its carry, as one that times out does, gives its reason the same way.
#[test]
fn a_server_learns_its_io_failed_and_an_uncarried_end_reaches_its_carry() {
    let open_two = || {
        let mut core = EndpointCore::server(ScriptedEstablishment::default());
        core.start(Instant::from_millis(0), 9);
        let mut client = client_session(None);
        for from in [address(1), address(2)] {
            let payload = client_payload(&mut client, Instant::from_millis(0));
            core.pass_over(Instant::from_millis(0), vec![datagram(from, payload)]);
        }
        let keys = core.take_linked();
        (core, [keys[0].0, keys[1].0])
    };

    let (mut core, [carried, uncarried]) = open_two();
    assert_eq!(core.carry(Instant::from_millis(0), carried, 1), None);
    core.fail();
    let ended = |carrier| News::Ended {
        carrier,
        reason: UnlinkReason::SocketFailed,
    };
    assert_eq!(core.news, [ended(9), ended(1)]);
    assert_eq!(
        core.carry(Instant::from_millis(0), uncarried, 2),
        Some(UnlinkReason::SocketFailed)
    );
    // The reason goes with its carry: a second finds none.
    assert_eq!(core.carry(Instant::from_millis(0), uncarried, 2), None);

    // Past the idle timeout, 5 s, both time out: the carried one's carrier learns it, and the
    // uncarried one's reason waits for its carry.
    let (mut core, [carried, uncarried]) = open_two();
    assert_eq!(core.carry(Instant::from_millis(0), carried, 1), None);
    core.pass_over(Instant::from_millis(5_001), Vec::new());
    let [News::Ended { carrier: 1, reason }] = *core.news.make_contiguous() else {
        panic!("the carried packet session's carrier learns it ended");
    };
    assert_eq!(
        core.carry(Instant::from_millis(5_001), uncarried, 2),
        Some(reason)
    );
}

/// What a packet session opened before its peer's close reaches its host before its end: a
/// payload and the close that one pass reads are told a frame apart, the payload first, where a
/// close alone is told at the next frame. The ended packet session then drains, routed by its
/// address still: a repeat of the close makes no peer and draws no answer, the opening packet of
/// its peer's next makes one at once, and any datagram does again once the 3 probe timeouts,
/// 3,072 ms, passed since the close was read at 10 ms.
#[test]
fn an_end_follows_what_was_opened_and_a_drain_takes_the_closes_repeats() {
    let at = Instant::from_millis;
    let code = AppCode::new(42);
    let ended = Some(UnlinkReason::ClosedByPeer(code));
    // A server with one client's packet session, which its host carries as 1 and read "data" of.
    let linked = || {
        let mut core = EndpointCore::server(ScriptedEstablishment::default());
        let host = HostLinks::new(false);
        core.start(at(0), 9);
        let mut client = client_session(None);
        let first = client_payload(&mut client, at(0));
        core.pass_over(at(0), vec![datagram(address(1), first)]);
        (core, host, client)
    };
    // A frame of the host at `now`: how many payloads its link read by then, and its end.
    let frame = |core: &mut EndpointCore<u32>, host: &mut HostLinks, now| {
        core.frame_start(now, host);
        host.read();
        core.frame_end(now, host);
        let link = host.get(1).unwrap();
        (link.opened.len(), link.ended)
    };
    let close_of = |client: &mut PacketSession| {
        let mut out = Vec::new();
        client.close(at(10), code, &mut out);
        out.pop().unwrap().datagram
    };

    let (mut core, mut host, mut client) = linked();
    assert_eq!(frame(&mut core, &mut host, at(0)), (1, None));
    let last = client_payload(&mut client, at(10));
    let close = close_of(&mut client);
    let both = [last, close.clone()].map(|payload| datagram(address(1), payload));
    core.pass_over(at(10), both.into());
    assert_eq!(frame(&mut core, &mut host, at(10)), (2, None));
    assert_eq!(frame(&mut core, &mut host, at(20)), (2, ended));
    core.take_linked();
    // The close again, as its sender answers a packet with it: no peer, and no answer.
    let repeat = vec![datagram(address(1), close)];
    assert_eq!(core.pass_over(at(30), repeat).len(), 0);
    assert_eq!(core.take_linked(), []);
    // The client's next packet session opens from the same address: a peer at once.
    let mut out = Vec::new();
    client_session(None).ping(at(40), &mut out);
    let opening = vec![datagram(address(1), out.pop().unwrap().datagram)];
    core.pass_over(at(40), opening);
    let next: Vec<SocketAddr> = core.take_linked().iter().map(|&(_, at)| at).collect();
    assert_eq!(next, [address(1)]);

    // A close alone is told at the next frame; the drain ends at 10 + 3,072 ms, and the close's
    // repeat, which found the drain a millisecond before, is an unknown peer's packet after it.
    let (mut core, mut host, mut client) = linked();
    assert_eq!(frame(&mut core, &mut host, at(0)), (1, None));
    let close = close_of(&mut client);
    core.pass_over(at(10), vec![datagram(address(1), close.clone())]);
    assert_eq!(frame(&mut core, &mut host, at(10)), (1, ended));
    core.take_linked();
    for (now, peers) in [(3_081, 0), (3_082, 0), (3_083, 1)] {
        core.pass_over(at(now), vec![datagram(address(1), close.clone())]);
        assert_eq!(core.take_linked().len(), peers, "at {now} ms");
    }
}

/// A conditioner that holds more due datagrams than a hold routes gives a hold its room of them,
/// `HOLD_BATCH - DUE_SHARE`, 120, and keeps the rest due for the next hold: of 170 empty
/// datagrams, each routed as no packet session's, the first hold routes 120, takes none it does
/// not route and leaves work due, the conditioner's 50, which the second routes.
#[test]
fn a_pass_takes_from_its_conditioner_no_more_than_a_hold_routes() {
    let side = EndpointSide::Server {
        establish: Box::new(routed()),
    };
    let conditioner = LinkConditioner::new(LinkModel::perfect());
    let mut core = EndpointCore::<u32>::new(PacketSessionSetup::default(), side, Some(conditioner));
    let now = Instant::from_millis(5);
    let mut datagrams = vec![datagram(address(2), BytesMut::new()); HOLD_BATCH + 10];
    core.intake(now, &mut datagrams);
    let mut out = Vec::new();
    let rest = core.pass(now, &|_| MTU, &mut out);
    assert_eq!(
        rest,
        HoldRest {
            datagrams: 0,
            due: true,
            host_due: false,
        }
    );
    assert_eq!(core.next_deadline(), Some(now));
    let held = |core: &EndpointCore<u32>| core.conditioner.clone().unwrap();
    let mut left = held(&core);
    let mut count = 0;
    while left.pop_packet(now).is_some() {
        count += 1;
    }
    assert_eq!(count, HOLD_BATCH + 10 - (HOLD_BATCH - DUE_SHARE));
    let rest = core.pass(now, &|_| MTU, &mut out);
    assert_eq!(rest, HoldRest::default());
    assert_eq!(core.next_deadline(), None);
    assert!(out.is_empty());
}
