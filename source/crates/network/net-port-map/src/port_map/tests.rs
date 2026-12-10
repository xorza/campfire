use std::net::{Ipv4Addr, Ipv6Addr, SocketAddrV4, UdpSocket};
use std::time::Duration;

use super::*;
use crate::gateway::fake_gateway::FakeGateway;
use crate::map_io::fixture::{GUARD, closed};
use crate::map_times::Tries;
use crate::port_map::loopback_gateway::LoopbackGateway;
use crate::port_mapper::tests::REQUEST;
use crate::upnp_gateway::fake_router::FakeRouter;

/// The times of a test whose gateway and router stay silent: two tries, of 20 and 40 ms, and a
/// search of 50 ms, each waited out. No answer is awaited by them (02-engine-core.md, A test
/// waits for what must happen with no bound of its own).
const SILENT: MapTimes = MapTimes {
    tries: Tries {
        first: Duration::from_millis(20),
        count: 2,
    },
    search: Duration::from_millis(50),
    ..MapTimes::DEFAULT
};
/// The times of a test whose gateway answers, from a thread of its own: one try and a deletion
/// that each wait as long as the slowest runner takes, and end at the answer.
const ANSWERED: MapTimes = MapTimes {
    tries: Tries {
        first: GUARD,
        count: 1,
    },
    delete: GUARD,
    ..MapTimes::DEFAULT
};

/// A map of `REQUEST` by `times`, its draws from the OS.
fn map(routes: Routes, times: MapTimes) -> PortMap {
    PortMap::of(PortMapper::new(REQUEST, routes, times, Random::os())).unwrap()
}

#[test]
fn a_dropped_map_wakes_its_thread_which_deletes_the_mapping() {
    let external = SocketAddrV4::new(Ipv4Addr::new(203, 0, 113, 7), 50_000);
    let gateway =
        LoopbackGateway::start(move |request| vec![FakeGateway::pcp_reply(request, 0, external)]);
    let routes = Routes::At {
        pcp: gateway.address,
        ssdp: closed().into(),
        announce: closed(),
        gateway_announce: closed(),
    };
    let map = map(routes, ANSWERED);
    assert_eq!(gateway.requests_once(1).len(), 1);
    // The thread waits an hour to renew; the drop wakes it, and returns once it deleted the
    // mapping and ended.
    drop(map);
    let requests = gateway.requests();
    assert_eq!(requests.len(), 2);
    // The deletion: a lifetime of 0.
    assert_eq!(requests[1][4..8], [0; 4]);
}

#[test]
fn a_router_forwards_to_a_socket_that_takes_ipv4_and_not_loopback() {
    for (ip, forwardable) in [
        (IpAddr::V4(Ipv4Addr::UNSPECIFIED), true),
        (IpAddr::V4(Ipv4Addr::new(192, 168, 0, 5)), true),
        (IpAddr::V4(Ipv4Addr::LOCALHOST), false),
        (IpAddr::V6(Ipv6Addr::UNSPECIFIED), true),
        (IpAddr::V6(Ipv6Addr::LOCALHOST), false),
        (
            IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1)),
            false,
        ),
    ] {
        assert_eq!(
            PortMap::is_forwardable(SocketAddr::new(ip, 4433)),
            forwardable,
            "{ip}"
        );
    }
}

#[test]
fn an_announcement_cuts_the_wait_after_a_turn_that_mapped_nothing() {
    // No PCP server, and a search no router answers: the turn maps nothing, and waits its
    // retry of 30 minutes, which a router's announcement cuts short. What the mapper then does
    // through the router is its own test's; here the router's documents are at an address
    // nothing serves, and the turn the announcement started shows by its search.
    let searched = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    searched.set_read_timeout(Some(GUARD)).unwrap();
    let announce = closed();
    let routes = Routes::At {
        pcp: closed(),
        ssdp: searched.local_addr().unwrap(),
        announce,
        gateway_announce: closed(),
    };
    let map = map(routes, SILENT);
    let sender = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    sender
        .send_to(&FakeRouter::announcement_at(closed()), announce)
        .unwrap();
    // A search is a datagram for each of its three targets: the first turn's three, then the
    // three of the turn the announcement started, 30 minutes before the retry's.
    let mut datagram = [0; 1500];
    for search in 0..2 {
        for target in 0..3 {
            let read = searched.recv_from(&mut datagram);
            assert!(read.is_ok(), "search {search}, target {target}: {read:?}");
        }
    }
    drop(map);
}

#[test]
fn a_gateways_announcement_cuts_the_wait_after_a_turn_that_mapped_nothing() {
    // A gateway that answers no request, and a search no router answers: the turn asks the
    // gateway `SILENT`'s two tries, maps nothing, and waits its retry of 30 minutes. The
    // gateway's announcement that it started, the first the map hears of its time, cuts the
    // wait to the restart's, here none: the next turn asks it again.
    let gateway = LoopbackGateway::start(|_| vec![]);
    let unanswered = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let gateway_announce = closed();
    let routes = Routes::At {
        pcp: gateway.address,
        ssdp: unanswered.local_addr().unwrap(),
        announce: closed(),
        gateway_announce,
    };
    let times = MapTimes {
        restart: Duration::ZERO,
        ..SILENT
    };
    let map = map(routes, times);
    assert_eq!(gateway.requests_once(2).len(), 2);
    gateway.announce(&FakeGateway::pcp_announcement(3), gateway_announce);
    assert_eq!(gateway.requests_once(4).len(), 4);
    drop(map);
}
