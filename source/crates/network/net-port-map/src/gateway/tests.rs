use std::net::SocketAddr;
use std::sync::atomic::Ordering;

use campfire_net_core::Random;

use super::*;
use crate::gateway::fake_gateway::{FakeGateway, GUARD};
use crate::map_times::{MapTimes, Tries};
use crate::map_turn::fixture::OwnedMapTurn;
use crate::nat_pmp_map::NatPmpRefusal;
use crate::pcp_map::PcpRefusal;

const EXTERNAL: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(203, 0, 113, 7), 50_000);
const LIFETIME: Duration = Duration::from_secs(7200);
const REQUEST: MapRequest = MapRequest {
    internal_port: 4433,
    name: "campfire-test",
};
/// A mapping of `LIFETIME`, by tries short enough for a test: 20, 40 and 80 ms.
const TIMES: MapTimes = MapTimes {
    lifetime: LIFETIME,
    tries: Tries {
        first: Duration::from_millis(20),
        count: 3,
    },
    ..MapTimes::DEFAULT
};

fn nonce() -> MapNonce {
    MapNonce::random(&mut Random::seeded(0))
}

/// Maps `REQUEST` by `TIMES`, anew or `renewed`, with a stop that never comes.
fn map(client: &mut Gateway, renewed: Option<&Mapping>) -> Result<Mapping, PortMapError> {
    client.map(REQUEST, renewed, &mut OwnedMapTurn::new(TIMES).turn())
}

#[test]
fn a_pcp_mapping_is_renewed_with_its_nonce_at_its_address_and_deleted() {
    let gateway = FakeGateway::start(|request| vec![FakeGateway::pcp_reply(request, 0, EXTERNAL)]);
    let mut client = Gateway::connect(gateway.address, nonce()).unwrap();
    let mut turn = OwnedMapTurn::new(TIMES);
    let mapping = client.map(REQUEST, None, &mut turn.turn()).unwrap();
    assert_eq!(
        mapping,
        Mapping {
            external_port: 50_000,
            address: Some(*EXTERNAL.ip()),
            lifetime: LIFETIME,
            by: MappedBy::Pcp,
        }
    );
    // The turn keeps the gateway's time as the grant gave it, the fake's 1,000 s.
    assert_eq!(turn.epoch.map(|epoch| epoch.seconds), Some(1000));
    let renewed = map(&mut client, Some(&mapping)).unwrap();
    assert_eq!(renewed, mapping);
    client.delete(4433, GUARD).unwrap();

    let host = Ipv4Addr::LOCALHOST;
    let request = |external, lifetime| PcpMap {
        nonce: nonce(),
        client: host,
        internal_port: 4433,
        external,
        lifetime,
    };
    // The first asks for no address, the renewal for the one granted, and the deletion for none,
    // a lifetime of 0; all three name the mapping by its one nonce.
    assert_eq!(
        gateway.distinct_requests(),
        [
            request(NO_EXTERNAL, LIFETIME).encode().to_vec(),
            request(EXTERNAL, LIFETIME).encode().to_vec(),
            request(NO_EXTERNAL, Duration::ZERO).encode().to_vec(),
        ]
    );
}

#[test]
fn a_gateway_that_answers_pcp_with_version_0_is_asked_by_nat_pmp_from_then_on() {
    let gateway = FakeGateway::start(|request| {
        vec![match request[..2] {
            // NAT-PMP's Unsupported Version, epoch 5.
            [2, _] => vec![0, 0, 0, 1, 0, 0, 0, 5],
            // A mapping of the request's internal port to 50,000 for 3,600 s, epoch 1,000 s.
            [0, 1] => {
                let mut reply = vec![0, 129, 0, 0, 0, 0, 0x03, 0xe8];
                reply.extend(&request[4..6]);
                reply.extend([0xc3, 0x50, 0, 0, 0x0e, 0x10]);
                reply
            }
            [0, 0] => vec![0, 128, 0, 0, 0, 0, 0x03, 0xe8, 203, 0, 113, 7],
            _ => unreachable!("the client sends PCP and NAT-PMP alone"),
        }]
    });
    let mut client = Gateway::connect(gateway.address, nonce()).unwrap();
    let mut turn = OwnedMapTurn::new(TIMES);
    let mapping = client.map(REQUEST, None, &mut turn.turn()).unwrap();
    assert_eq!(
        mapping,
        Mapping {
            external_port: 50_000,
            address: None,
            lifetime: Duration::from_secs(3600),
            by: MappedBy::NatPmp,
        }
    );
    assert_eq!(turn.epoch.map(|epoch| epoch.seconds), Some(1000));
    // Each reply gives the turn the gateway's time: 5 s as it refuses PCP's version, then the
    // 1,000 s of its address.
    let mut turn = OwnedMapTurn::new(TIMES);
    assert_eq!(client.address(&mut turn.turn()).unwrap(), *EXTERNAL.ip());
    assert_eq!(turn.epoch.map(|epoch| epoch.seconds), Some(1000));
    assert_eq!(map(&mut client, Some(&mapping)).unwrap(), mapping);
    client.delete(4433, GUARD).unwrap();
    let requests = gateway.distinct_requests();
    let kinds: Vec<[u8; 2]> = requests
        .iter()
        .map(|request| [request[0], request[1]])
        .collect();
    // PCP, then NAT-PMP's mapping, its address apart, its renewal and its deletion.
    assert_eq!(kinds, [[2, 1], [0, 1], [0, 0], [0, 1], [0, 1]]);
    // The first mapping suggests no port, its renewal the one granted, and the deletion asks for
    // none for no time.
    let request = |external_port, lifetime| {
        NatPmpMap {
            internal_port: 4433,
            external_port,
            lifetime,
        }
        .encode()
        .to_vec()
    };
    assert_eq!(requests[1], request(0, LIFETIME));
    assert_eq!(requests[3], request(50_000, LIFETIME));
    assert_eq!(requests[4], request(0, Duration::ZERO));
}

#[test]
fn a_silent_gateway_is_asked_each_try_and_given_up() {
    let gateway = FakeGateway::start(|_| vec![]);
    let mut client = Gateway::connect(gateway.address, nonce()).unwrap();
    let start = Instant::now();
    let error = map(&mut client, None).unwrap_err();
    assert!(matches!(error, PortMapError::NoAnswer), "{error:?}");
    // 20 + 40 + 80 ms of waits, each after its own request.
    assert!(start.elapsed() >= Duration::from_millis(140));
    assert_eq!(gateway.requests_once(3).len(), 3);
    // A deletion is one request, given up after its wait.
    let error = client.delete(4433, Duration::from_millis(20)).unwrap_err();
    assert!(matches!(error, PortMapError::NoAnswer), "{error:?}");
    let requests = gateway.requests_once(4);
    assert_eq!(requests.len(), 4);
    assert_eq!(requests[3][4..8], [0; 4]);
}

#[test]
fn a_reply_to_another_request_is_passed_over_and_a_refusal_is_the_answer() {
    // Before the answer: bytes that do not read, a grant and a refusal of another nonce, and a
    // refusal of the header alone, which names no request.
    let gateway = FakeGateway::start(|request| {
        let reply = |result, lasts: u32| {
            let mut reply = FakeGateway::pcp_reply(request, result, EXTERNAL);
            reply[4..8].copy_from_slice(&lasts.to_be_bytes());
            reply
        };
        let other = |mut reply: Vec<u8>| {
            reply[24] ^= 1;
            reply
        };
        let mut header_alone = reply(8, 10);
        header_alone.truncate(24);
        vec![
            vec![9, 9, 9],
            other(reply(0, 7200)),
            other(reply(8, 10)),
            header_alone,
            reply(2, 30),
        ]
    });
    let mut client = Gateway::connect(gateway.address, nonce()).unwrap();
    let error = map(&mut client, None).unwrap_err();
    assert!(
        matches!(
            error,
            PortMapError::PcpRefused {
                refusal: PcpRefusal::NotAuthorized,
                lasts,
            } if lasts == Duration::from_secs(30)
        ),
        "{error:?}"
    );
    assert_eq!(gateway.distinct_requests().len(), 1);

    let gateway = FakeGateway::start(|request| {
        vec![match request[0] {
            2 => vec![0, 0, 0, 1, 0, 0, 0, 5],
            _ => vec![0, 129, 0, 2, 0, 0, 0, 5],
        }]
    });
    let mut client = Gateway::connect(gateway.address, nonce()).unwrap();
    let error = map(&mut client, None).unwrap_err();
    assert!(
        matches!(
            error,
            PortMapError::NatPmpRefused(NatPmpRefusal::NotAuthorized)
        ),
        "{error:?}"
    );
}

#[test]
fn a_gateway_port_no_server_listens_on_is_told_at_once() {
    // A port that was bound and let go: the OS answers the request with ICMP.
    let closed = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let SocketAddr::V4(address) = closed.local_addr().unwrap() else {
        unreachable!()
    };
    drop(closed);
    let mut client = Gateway::connect(address, nonce()).unwrap();
    // The OS's answer, not the tries' silence, gives `NoServer`.
    let error = map(&mut client, None).unwrap_err();
    assert!(matches!(error, PortMapError::NoServer), "{error:?}");
}

#[test]
fn a_stop_ends_a_request_before_its_next_try() {
    let gateway = FakeGateway::start(|_| vec![]);
    let client = Gateway::connect(gateway.address, nonce()).unwrap();
    let mut turn = OwnedMapTurn::new(TIMES);
    turn.stop.store(true, Ordering::SeqCst);
    let error = client.address(&mut turn.turn()).unwrap_err();
    assert!(matches!(error, PortMapError::Stopped), "{error:?}");
    // No try went, so no wait came.
    assert_eq!(gateway.requests(), Vec::<Vec<u8>>::new());
}

#[test]
fn a_request_reads_off_the_answers_that_came_past_the_one_before() {
    // A gateway that answers the first mapping twice, at port 50,000, as one slow to answer does
    // for each try, and its renewal at 50,001.
    let gateway = FakeGateway::start(|request| {
        let renewal = request[42..44] != [0; 2];
        let port = if renewal { 50_001 } else { 50_000 };
        let reply = FakeGateway::pcp_reply(request, 0, SocketAddrV4::new(*EXTERNAL.ip(), port));
        if renewal {
            vec![reply]
        } else {
            vec![reply.clone(), reply]
        }
    });
    let mut client = Gateway::connect(gateway.address, nonce()).unwrap();
    let first = map(&mut client, None).unwrap();
    assert_eq!(first.external_port, 50_000);
    // The second answer waits on the socket, and names the renewal's mapping as its own would.
    client.socket.set_read_timeout(Some(GUARD)).unwrap();
    client.socket.peek(&mut [0; MESSAGE_MAX]).unwrap();
    let renewed = map(&mut client, Some(&first)).unwrap();
    assert_eq!(renewed.external_port, 50_001);
}
