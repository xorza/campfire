use std::net::{Ipv4Addr, UdpSocket};

use super::*;
use crate::driven_net::DrivenNet;
use crate::map_io::fixture::GUARD;

/// The OS's own sockets: a search reaches a router on loopback, a datagram for each target,
/// and reads the router's answer, which waits on the search's socket before the read
/// starts, so no thread races it.
#[test]
fn a_search_on_the_os_sockets_reads_a_routers_answer() {
    let router = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    router.set_read_timeout(Some(GUARD)).unwrap();
    let address = router.local_addr().unwrap();
    let mut search = SsdpSearch::send(&MapIo::Os, address, GUARD).unwrap();
    let mut datagram = [0; ANSWER_MAX];
    let mut searcher = None;
    for target in TARGETS {
        let (read, from) = router.recv_from(&mut datagram).unwrap();
        let request = str::from_utf8(&datagram[..read]).unwrap();
        assert!(request.starts_with("M-SEARCH * HTTP/1.1\r\n"), "{request}");
        assert!(request.contains(&format!("ST: {target}\r\n")), "{request}");
        searcher = Some(from);
    }
    let location = format!("http://{address}/desc.xml");
    let answer = format!("HTTP/1.1 200 OK\r\nLOCATION: {location}\r\n\r\n");
    router
        .send_to(answer.as_bytes(), searcher.unwrap())
        .unwrap();
    let found = search.next_location().map(|location| location.whole());
    assert_eq!(found.as_deref(), Some(location.as_str()));
}

/// A search reads on past an error of a read for each of its three datagrams, as Windows
/// answers one by an ICMP error, and ends at once past them, where it read on to its
/// deadline: a router's answer behind three errors is found, and behind four it is not,
/// each with no wait of the clock.
#[test]
fn a_search_reads_past_an_error_a_datagram_and_ends_past_them() {
    let location = "http://192.0.2.1:5000/desc.xml";
    for (failing, found) in [(3, Some(location)), (4, None), (usize::MAX, None)] {
        let net = DrivenNet::start();
        let answer = format!("HTTP/1.1 200 OK\r\nlocation: {location}\r\n\r\n");
        net.serve_datagrams(DrivenNet::SSDP.into(), move |_| {
            vec![answer.clone().into_bytes()]
        });
        let io = net.io();
        let mut search = SsdpSearch::send(&io, DrivenNet::SSDP.into(), GUARD).unwrap();
        net.fail_reads(failing);
        let location = search.next_location().map(|location| location.whole());
        assert_eq!(location.as_deref(), found, "{failing}");
        assert_eq!(net.elapsed(), Duration::ZERO, "{failing}");
    }
}

/// A search's answer of success gives its location at its sender's address; an answer of
/// failure, a location at another address, an announcement and a non-text datagram are none.
#[test]
fn an_answer_of_success_at_its_senders_address_gives_its_location() {
    let router = SocketAddr::from((Ipv4Addr::new(192, 168, 0, 1), 1900));
    let answer = |start: &str, location: &str| {
        format!("{start}\r\nST: upnp:rootdevice\r\nlocation: {location}\r\n\r\n").into_bytes()
    };
    let own = "http://192.168.0.1:5000/desc.xml";
    assert_eq!(
        SsdpSearch::answer(&answer("HTTP/1.1 200 OK", own), router)
            .map(|location| location.whole())
            .as_deref(),
        Some(own)
    );
    for datagram in [
        answer("HTTP/1.1 404 Not Found", own),
        answer("HTTP/1.1 200 OK", "http://192.168.0.9:5000/desc.xml"),
        answer("NOTIFY * HTTP/1.1", own),
        vec![0xff, 0xfe],
    ] {
        assert_eq!(SsdpSearch::answer(&datagram, router), None);
    }
}
