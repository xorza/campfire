use std::net::UdpSocket;
use std::sync::atomic::AtomicUsize;

use super::*;
use crate::gateway::fake_gateway::{FakeGateway, GUARD};
use crate::map_times::Tries;
use crate::nat_pmp_map::NatPmpMap;
use crate::pcp_map::PcpMap;
use crate::upnp_gateway::fake_router::{Answer, FakeRouter};

const EXTERNAL: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(203, 0, 113, 7), 50_000);
/// The test server's port and name.
pub(crate) const REQUEST: MapRequest = MapRequest {
    internal_port: 4433,
    name: "campfire-test",
};
/// The production times, with tries and waits short enough for a test.
pub(crate) const TIMES: MapTimes = MapTimes {
    tries: Tries {
        first: Duration::from_millis(20),
        count: 2,
    },
    search: Duration::from_millis(50),
    delete: Duration::from_millis(100),
    ..MapTimes::DEFAULT
};
/// `TIMES` with a search a fake router answers on the slowest runner: a search ends at the first
/// router whose documents read, so a run that works never waits it out.
const ANSWERED: MapTimes = MapTimes {
    search: GUARD,
    ..TIMES
};

/// An address of loopback no server listens on: a port bound and let go.
pub(crate) fn closed() -> SocketAddrV4 {
    let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let SocketAddr::V4(address) = socket.local_addr().unwrap() else {
        unreachable!()
    };
    address
}

/// A gateway at `pcp` and a router that answers a search at `ssdp`, their announcements heard
/// where none comes.
fn routes(pcp: SocketAddrV4, ssdp: SocketAddr) -> Routes {
    Routes::At {
        pcp,
        ssdp,
        announce: closed(),
        gateway_announce: closed(),
    }
}

/// The address of a socket that reads a search and never answers, which the search waits its
/// whole time for.
fn silent(socket: &UdpSocket) -> SocketAddr {
    socket.local_addr().unwrap()
}

/// When a mapping of `TIMES`' 7,200 s renews by the draw of seed 0's 3rd or 4th word: its low 16
/// bits d, 0x454F = 17,743 or 0x81EC = 33,260, give 7,200 s × (4 × 65,535 + d) / (8 × 65,535),
/// 16,792,980 or 17,724,000 over 4,369 s, to the nanosecond below.
const BY_WORD_3: Duration = Duration::from_nanos(3_843_666_742_961);
const BY_WORD_4: Duration = Duration::from_nanos(4_056_763_561_455);

/// A mapper of `REQUEST` whose draws come from seed 0, `SplitMix64`'s reference sequence: its
/// nonce takes the first two words, and each renewal's time one.
fn seeded(routes: Routes, times: MapTimes) -> PortMapper {
    PortMapper::new(REQUEST, routes, times, Random::seeded(0))
}

/// A turn with a stop that never comes.
fn turn(mapper: &mut PortMapper) -> Duration {
    mapper.turn(&AtomicBool::new(false))
}

fn mapping(mapper: &PortMapper) -> Option<Mapping> {
    mapper.held.as_ref().map(|held| held.mapping)
}

/// A gateway that speaks NAT-PMP alone, as it answers PCP's version 2 with Unsupported Version:
/// it grants port 50,000 for 3,600 s, and gives 203.0.113.7 as its address outside when
/// `answers_address`, each reply 1,000 s after it started.
fn nat_pmp_gateway(answers_address: bool) -> FakeGateway {
    FakeGateway::start(move |request| match request[..2] {
        [2, _] => vec![vec![0, 0, 0, 1, 0, 0, 0, 5]],
        [0, 1] => {
            let mut reply = vec![0, 129, 0, 0, 0, 0, 0x03, 0xe8];
            reply.extend(&request[4..6]);
            reply.extend([0xc3, 0x50, 0, 0, 0x0e, 0x10]);
            vec![reply]
        }
        [0, 0] if answers_address => vec![vec![0, 128, 0, 0, 0, 0, 0x03, 0xe8, 203, 0, 113, 7]],
        _ => vec![],
    })
}

#[test]
fn a_pcp_mapping_is_renewed_within_its_lifetime_and_deleted_at_the_end() {
    let gateway = FakeGateway::start(|request| vec![FakeGateway::pcp_reply(request, 0, EXTERNAL)]);
    let mut mapper = seeded(routes(gateway.address, closed().into()), TIMES);
    assert_eq!(turn(&mut mapper), BY_WORD_3);
    let first = mapping(&mapper).unwrap();
    assert_eq!(first.external(), Some(EXTERNAL));
    assert_eq!(first.by, MappedBy::Pcp);
    assert_eq!(turn(&mut mapper), BY_WORD_4);
    assert_eq!(mapping(&mapper), Some(first));
    mapper.end();
    assert_eq!(mapping(&mapper), None);
    // The nonce of seed 0's first two words, as `Random` gives them.
    let nonce = MapNonce::random(&mut Random::seeded(0));
    let request = |external, lifetime| {
        PcpMap {
            nonce,
            client: Ipv4Addr::LOCALHOST,
            internal_port: 4433,
            external,
            lifetime,
        }
        .encode()
        .to_vec()
    };
    let unspecified = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0);
    assert_eq!(
        gateway.requests(),
        [
            request(unspecified, TIMES.lifetime),
            request(EXTERNAL, TIMES.lifetime),
            request(unspecified, Duration::ZERO),
        ]
    );
}

#[test]
fn a_renewal_the_gateway_refuses_maps_the_port_anew_in_the_same_turn_under_the_same_nonce() {
    // The gateway grants, fails the renewal, NETWORK_FAILURE, and grants again; it holds the
    // mapping to the nonce it first took, and refuses any other, NOT_AUTHORIZED (RFC 6887
    // §11.3), which a mapping anew under a nonce of its own would meet.
    let gateway = {
        let answered = AtomicUsize::new(0);
        let mut owner: Option<Vec<u8>> = None;
        FakeGateway::start(move |request| {
            let nonce = &request[24..36];
            let result = if owner.get_or_insert_with(|| nonce.to_vec()) != nonce {
                2
            } else if answered.fetch_add(1, Ordering::Relaxed) == 1 {
                7
            } else {
                0
            };
            vec![FakeGateway::pcp_reply(request, result, EXTERNAL)]
        })
    };
    let mut mapper = seeded(routes(gateway.address, closed().into()), TIMES);
    assert_eq!(turn(&mut mapper), BY_WORD_3);
    assert_eq!(turn(&mut mapper), BY_WORD_4);
    assert_eq!(
        mapping(&mapper).and_then(|mapping| mapping.external()),
        Some(EXTERNAL)
    );
    let requests = gateway.requests();
    let nonces: Vec<[u8; 12]> = requests
        .iter()
        .map(|request| request[24..36].try_into().unwrap())
        .collect();
    // The bytes of 0xE220A8397B1DCDAF, then the low 4 of 0x6E789E6AA1B965F4.
    let first = [175, 205, 29, 123, 57, 168, 32, 226, 244, 101, 185, 161];
    assert_eq!(nonces, [first, first, first]);
    // The renewal suggests the address it holds, and the mapping anew none.
    let suggested: Vec<&[u8]> = requests.iter().map(|request| &request[42..44]).collect();
    assert_eq!(suggested, [[0, 0], [0xc3, 0x50], [0, 0]]);
}

#[test]
fn a_gateway_with_no_pcp_server_gives_way_to_a_upnp_router() {
    let fake = FakeRouter::start(|_| Answer::Done);
    let mut mapper = seeded(routes(closed(), fake.ssdp()), ANSWERED);
    assert_eq!(turn(&mut mapper), BY_WORD_3);
    assert_eq!(
        mapping(&mapper),
        Some(Mapping {
            external_port: 4433,
            address: Some(FakeRouter::EXTERNAL_IP),
            lifetime: TIMES.lifetime,
            by: MappedBy::Upnp,
        })
    );
    mapper.end();
    let actions: Vec<String> = fake.calls().into_iter().map(|call| call.action).collect();
    assert_eq!(
        actions,
        [
            "AddPortMapping",
            "GetExternalIPAddress",
            "DeletePortMapping"
        ]
    );
}

#[test]
fn a_grant_whose_address_does_not_read_is_held_and_deleted_at_the_end() {
    // A NAT-PMP gateway that never answers the request of its address outside.
    let gateway = nat_pmp_gateway(false);
    let mut mapper = seeded(routes(gateway.address, closed().into()), TIMES);
    // The renewal of 3,600 s by the 3rd word's 17,743: 3,600 s × (4 × 65,535 + 17,743) /
    // (8 × 65,535) = 8,396,490 / 4,369 s.
    assert_eq!(turn(&mut mapper), Duration::from_nanos(1_921_833_371_480));
    assert_eq!(
        mapping(&mapper),
        Some(Mapping {
            external_port: 50_000,
            address: None,
            lifetime: Duration::from_secs(3600),
            by: MappedBy::NatPmp,
        })
    );
    mapper.end();
    assert_eq!(mapping(&mapper), None);
    let deletion = NatPmpMap {
        internal_port: 4433,
        external_port: 0,
        lifetime: Duration::ZERO,
    };
    let requests = gateway.requests();
    // PCP, the mapping, the address asked TIMES' two tries, and the deletion.
    let kinds: Vec<[u8; 2]> = requests
        .iter()
        .map(|request| [request[0], request[1]])
        .collect();
    assert_eq!(kinds, [[2, 1], [0, 1], [0, 0], [0, 0], [0, 1]]);
    assert_eq!(requests[4], deletion.encode().to_vec());
}

#[test]
fn a_stop_ends_a_turn_before_its_next_request() {
    let gateway = FakeGateway::start(|request| vec![FakeGateway::pcp_reply(request, 0, EXTERNAL)]);
    let router = FakeRouter::start(|_| Answer::Done);
    let mut mapper = seeded(routes(gateway.address, router.ssdp()), TIMES);
    assert_eq!(mapper.turn(&AtomicBool::new(true)), Duration::ZERO);
    assert_eq!(mapping(&mapper), None);
    assert!(!mapper.told);
    assert_eq!(gateway.requests(), Vec::<Vec<u8>>::new());
    assert_eq!(router.calls().len(), 0);

    // A mapping held when the map stops is kept for the end, and its renewal sends nothing. The
    // stopped turn drew nothing.
    assert_eq!(turn(&mut mapper), BY_WORD_3);
    let held = mapping(&mapper);
    assert_eq!(mapper.turn(&AtomicBool::new(true)), Duration::ZERO);
    assert_eq!(mapping(&mapper), held);
    assert_eq!(gateway.requests().len(), 1);
}

#[test]
fn a_port_no_router_maps_waits_its_retry_and_a_router_that_announces_itself_maps_it_at_once() {
    let unanswered = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let mut mapper = seeded(routes(closed(), silent(&unanswered)), TIMES);
    assert_eq!(turn(&mut mapper), TIMES.retry);
    assert!(mapper.told);
    assert_eq!(mapping(&mapper), None);
    // A router announces itself, as a host firewall drops its answer to the search: it starts a
    // turn at once, which maps the port through it; its next announcement starts none.
    let router = FakeRouter::start(|_| Answer::Done);
    let from = SocketAddr::from((Ipv4Addr::LOCALHOST, 41_952));
    assert!(!mapper.hear_router(b"M-SEARCH * HTTP/1.1\r\n\r\n", from));
    // The same announcement from another host, of its own address, is not taken: only the
    // gateway, at 127.0.0.1 here, announces a router.
    let other = SocketAddr::from((Ipv4Addr::new(192, 0, 2, 7), 41_952));
    let spoofed = String::from_utf8(router.announcement())
        .unwrap()
        .replace("127.0.0.1", "192.0.2.7");
    assert!(!mapper.hear_router(spoofed.as_bytes(), other));
    assert!(mapper.hear_router(&router.announcement(), from));
    assert_eq!(turn(&mut mapper), BY_WORD_3);
    let by_router = SocketAddrV4::new(FakeRouter::EXTERNAL_IP, 4433);
    assert_eq!(
        mapping(&mapper).and_then(|mapping| mapping.external()),
        Some(by_router)
    );
    assert!(!mapper.hear_router(&router.announcement(), from));
    mapper.end();
    let calls = router.calls();
    let actions: Vec<&str> = calls.iter().map(|call| call.action.as_str()).collect();
    assert_eq!(
        actions,
        [
            "AddPortMapping",
            "GetExternalIPAddress",
            "DeletePortMapping"
        ]
    );
}

#[test]
fn a_pcp_refusal_is_asked_again_once_its_lifetime_ends() {
    // NOT_AUTHORIZED for the 7,000 s an earlier run's mapping has left, NO_RESOURCES for 30 s,
    // and NETWORK_FAILURE for 1 s, which the floor of 4 s lifts. A refusal past the 7,200 s a
    // mapping lasts, 7,201 s or about 136 years, waits those 7,200 s.
    for (result, lasts, wait) in [
        (2, 7000, Duration::from_secs(7000)),
        (2, 7201, TIMES.lifetime),
        (2, u32::MAX, TIMES.lifetime),
        (8, 30, Duration::from_secs(30)),
        (7, 1, RENEWAL_MIN),
    ] {
        let gateway = FakeGateway::start(move |request| {
            let mut reply = FakeGateway::pcp_reply(request, result, EXTERNAL);
            reply[4..8].copy_from_slice(&u32::to_be_bytes(lasts));
            vec![reply]
        });
        let unanswered = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let mut mapper = seeded(routes(gateway.address, silent(&unanswered)), TIMES);
        assert_eq!(turn(&mut mapper), wait, "result {result}");
        assert_eq!(mapping(&mapper), None);
    }
}

#[test]
fn a_gateway_that_says_it_started_again_is_asked_again_within_its_restart_time() {
    let gateway = FakeGateway::start(|request| vec![FakeGateway::pcp_reply(request, 0, EXTERNAL)]);
    let from = SocketAddr::V4(gateway.address);
    let mut mapper = seeded(routes(gateway.address, closed().into()), TIMES);
    // Before a turn read the gateway's address, no announcement is its.
    let announcement = FakeGateway::pcp_announcement;
    assert_eq!(
        mapper.hear_gateway(&announcement(0), from, Instant::now()),
        None
    );
    // The grant came 1,000 s after the gateway started.
    assert_eq!(turn(&mut mapper), BY_WORD_3);
    let granted = mapper.held.as_ref().unwrap().granted_at;
    let mut hear = |epoch, from, after_s| {
        let now = granted + Duration::from_secs(after_s);
        mapper.hear_gateway(&announcement(epoch), from, now)
    };
    // A second later it says it started just now. The 4th word draws 33,260 of 65,535 of the 5 s
    // a restart waits, 166,300 / 65,535 s, which comes before the 4 s that part two requests for
    // one mapping: so 3 s from now.
    assert_eq!(hear(0, from, 1), Some(Duration::from_secs(3)));
    // It says so again, as a gateway does up to ten times, and then keeps its pace: no turn.
    assert_eq!(hear(1, from, 2), None);
    assert_eq!(hear(199, from, 200), None);
    // Any other host's word is not the gateway's.
    let other = SocketAddr::from((Ipv4Addr::new(192, 0, 2, 7), gateway.address.port()));
    assert_eq!(hear(0, other, 200), None);
    // Its time a second back is its rounding, and two a restart. The 5th word draws 29,851:
    // 5 s × 29,851 / 65,535 = 149,255 / 65,535 s, to the nanosecond below.
    assert_eq!(hear(198, from, 200), None);
    assert_eq!(
        hear(196, from, 200),
        Some(Duration::from_nanos(2_277_485_313))
    );
    // The turn it starts renews the mapping, under its nonce, at the address it holds.
    turn(&mut mapper);
    let requests = gateway.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1][24..36], requests[0][24..36]);
    assert_eq!(requests[1][42..44], [0xc3, 0x50]);
}

#[test]
fn a_gateways_first_word_maps_a_port_no_router_mapped_and_its_new_address_is_the_mappings() {
    // No PCP server and no router: the turn maps nothing. The gateway then says it started, the
    // first the map hears of its time, which starts a turn: the 3rd word draws 17,743, and
    // 5 s × 17,743 / 65,535 = 88,715 / 65,535 s, to the nanosecond below.
    let unanswered = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let pcp = closed();
    let mut mapper = seeded(routes(pcp, silent(&unanswered)), TIMES);
    assert_eq!(turn(&mut mapper), TIMES.retry);
    let now = Instant::now();
    assert_eq!(
        mapper.hear_gateway(&FakeGateway::pcp_announcement(7), pcp.into(), now),
        Some(Duration::from_nanos(1_353_704_127))
    );
    // In step with the clock since, it starts none.
    let later = now + Duration::from_secs(100);
    assert_eq!(
        mapper.hear_gateway(&FakeGateway::pcp_announcement(107), pcp.into(), later),
        None
    );

    // A NAT-PMP gateway's mapping, its address outside read 1,000 s after the gateway started.
    let gateway = nat_pmp_gateway(true);
    let from = SocketAddr::V4(gateway.address);
    let mut mapper = seeded(routes(gateway.address, closed().into()), TIMES);
    turn(&mut mapper);
    let held = mapping(&mapper).unwrap();
    assert_eq!(held.address, Some(Ipv4Addr::new(203, 0, 113, 7)));
    let granted = mapper.held.as_ref().unwrap().granted_at;
    let at = |after_s| granted + Duration::from_secs(after_s);
    let announcement = |epoch: u32, address: [u8; 4]| {
        let mut bytes = vec![0, 128, 0, 0];
        bytes.extend(epoch.to_be_bytes());
        bytes.extend(address);
        bytes
    };
    // 8 s later it announces another address, 1,008 s after it started: the mapping's from
    // then on, and no turn, as the mapping stands.
    let moved = announcement(1008, [198, 51, 100, 9]);
    assert_eq!(mapper.hear_gateway(&moved, from, at(8)), None);
    let moved = Mapping {
        address: Some(Ipv4Addr::new(198, 51, 100, 9)),
        ..held
    };
    assert_eq!(mapping(&mapper), Some(moved));
    // 16 s on it has run for 3 s: it started again, and its address waits for the turn's read.
    // The 4th word draws 33,260: 166,300 / 65,535 s, to the nanosecond below.
    let restarted = announcement(3, [203, 0, 113, 7]);
    assert_eq!(
        mapper.hear_gateway(&restarted, from, at(24)),
        Some(Duration::from_nanos(2_537_575_341))
    );
    assert_eq!(mapping(&mapper), Some(moved));
}

#[test]
fn a_renewal_falls_between_half_and_five_eighths_of_the_lifetime() {
    let hour = Duration::from_secs(3600);
    assert_eq!(PortMapper::renewal(hour, 0), Duration::from_mins(30));
    assert_eq!(
        PortMapper::renewal(hour, u16::MAX),
        Duration::from_secs(2250)
    );
    // Half the draws, 32,767.5 of 65,535, is 9/16 of the lifetime, 2,025 s; 32,768 is past it by
    // 450 s / 65,535 of a draw, about 3.4 ms.
    let middle = PortMapper::renewal(hour, 32_768);
    assert!(middle > Duration::from_secs(2025) && middle < Duration::from_millis(2_025_004));
    // A lifetime of 6 s renews at 3 s at the earliest, which the 4 s floor lifts.
    assert_eq!(PortMapper::renewal(Duration::from_secs(6), 0), RENEWAL_MIN);
}

#[test]
fn an_external_address_is_public_unless_a_nat_or_the_host_holds_it() {
    for (address, public) in [
        ([203, 0, 113, 7], true),
        ([8, 8, 8, 8], true),
        // RFC 1918: 10/8, 172.16/12, 192.168/16, each at both ends.
        ([10, 0, 0, 0], false),
        ([10, 255, 255, 255], false),
        ([172, 16, 0, 0], false),
        ([172, 31, 255, 255], false),
        ([172, 32, 0, 0], true),
        ([192, 168, 100, 120], false),
        // RFC 6598: 100.64/10, 100.64.0.0 to 100.127.255.255.
        ([100, 63, 255, 255], true),
        ([100, 64, 0, 0], false),
        ([100, 127, 255, 255], false),
        ([100, 128, 0, 0], true),
        ([169, 254, 1, 1], false),
        ([127, 0, 0, 1], false),
        ([0, 0, 0, 0], false),
    ] {
        assert_eq!(
            PortMapper::is_public(Ipv4Addr::from(address)),
            public,
            "{address:?}"
        );
    }
}
