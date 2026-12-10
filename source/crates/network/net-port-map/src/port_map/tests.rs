use std::net::{Ipv4Addr, Ipv6Addr, SocketAddrV4, UdpSocket};
use std::time::Duration;

use super::*;
use crate::gateway::fake_gateway::FakeGateway;
use crate::port_mapper::tests::{REQUEST, TIMES, closed};
use crate::upnp_gateway::fake_router::{Answer, FakeRouter};

/// A map of `REQUEST` by `times`, its draws from the OS.
fn map(routes: Routes, times: MapTimes) -> PortMap {
    PortMap::of(PortMapper::new(REQUEST, routes, times, Random::os())).unwrap()
}

#[test]
fn a_dropped_map_wakes_its_thread_which_deletes_the_mapping() {
    let external = SocketAddrV4::new(Ipv4Addr::new(203, 0, 113, 7), 50_000);
    let gateway =
        FakeGateway::start(move |request| vec![FakeGateway::pcp_reply(request, 0, external)]);
    let routes = Routes::At {
        pcp: gateway.address,
        ssdp: closed().into(),
        announce: closed(),
        gateway_announce: closed(),
    };
    let map = map(routes, TIMES);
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
    // retry of 30 minutes, which a router's announcement cuts short.
    let router = FakeRouter::start(|_| Answer::Done);
    let unanswered = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let announce = closed();
    let routes = Routes::At {
        pcp: closed(),
        ssdp: unanswered.local_addr().unwrap(),
        announce,
        gateway_announce: closed(),
    };
    let map = map(routes, TIMES);
    let sender = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    sender.send_to(&router.announcement(), announce).unwrap();
    // The mapping, which the router's address may follow before this thread reads the calls.
    let calls = router.calls_once("AddPortMapping");
    assert!(calls.iter().any(|call| call.action == "AddPortMapping"));
    drop(map);
    assert_eq!(router.calls().last().unwrap().action, "DeletePortMapping");
}

#[test]
fn a_gateways_announcement_cuts_the_wait_after_a_turn_that_mapped_nothing() {
    // A gateway that answers no request, and a search no router answers: the turn asks the
    // gateway `TIMES`' two tries, maps nothing, and waits its retry of 30 minutes. The gateway's
    // announcement that it started, the first the map hears of its time, cuts the wait to the
    // restart's, here none: the next turn asks it again.
    let gateway = FakeGateway::start(|_| vec![]);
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
        ..TIMES
    };
    let map = map(routes, times);
    assert_eq!(gateway.requests_once(2).len(), 2);
    gateway.announce(&FakeGateway::pcp_announcement(3), gateway_announce);
    assert_eq!(gateway.requests_once(4).len(), 4);
    drop(map);
}
