use std::net::{Ipv4Addr, TcpListener};

use campfire_protocol::internals::TestKey;

use super::*;
use crate::error::LinkError;
use crate::test_relay::TestRelay;
use crate::tests::{eventually, listing, now};

/// A relay of the writer, linked to none yet.
fn written(url: &RelayUrl) -> WrittenRelay {
    WrittenRelay {
        url: url.clone(),
        link: None,
    }
}

#[test]
fn a_relay_takes_an_event_it_holds_one_in_the_place_of_and_refuses_one_that_expired() {
    let relay = TestRelay::start();
    let mut relays = [written(relay.url())];
    let server = TestKey::server_signer();
    // One reading of the clock dates both listings, so the newer is a second newer whatever
    // second the test runs across.
    let at = now();
    let newer = listing(&server, 1, 1, 1, at + 1);
    assert!(RelayWriter::publish(&mut relays, &newer, Entropy::Fixed(3)).is_ok());
    assert!(relays[0].link.is_some());
    // An older listing of the session: the relay holds the newer in its place, and says
    // `duplicate:`, which the writer counts as taken.
    let older = listing(&server, 1, 1, 2, at);
    assert!(RelayWriter::publish(&mut relays, &older, Entropy::Fixed(3)).is_ok());
    // An event that expired: refused with the relay's reason, its link closed for the next.
    let tags = vec![vec!["expiration".to_owned(), (at - 10).to_string()]];
    let expired = NostrEvent::sign(&server, at - 20, 1, tags, String::new());
    let Err(RelayPublishError::Relays { failures }) =
        RelayWriter::publish(&mut relays, &expired, Entropy::Fixed(3))
    else {
        panic!("an expired event is refused");
    };
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].relay, *relay.url());
    assert!(
        matches!(&failures[0].cause, PublishCause::Refused(reason) if reason == "invalid: event expired"),
        "{:?}",
        failures[0].cause
    );
    assert!(relays[0].link.is_none());
    assert_eq!(relay.events(), [newer]);
}

#[test]
fn a_writer_to_a_relay_that_opens_no_link_fails_on_it_alone() {
    let relay = TestRelay::start();
    // A host that takes the connection and closes it before the WebSocket's handshake answers;
    // not a port nothing listens on, which Windows retries for 2 s before it refuses.
    let closing = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let closed: RelayUrl = format!("ws://{}", closing.local_addr().unwrap())
        .parse()
        .unwrap();
    let writer = RelayWriter::start(
        vec![closed.clone(), relay.url().clone()],
        NonZeroUsize::MIN,
        Entropy::Fixed(3),
    );
    let event = listing(&TestKey::server_signer(), 1, 1, 2, now());
    writer.give(event.clone());
    drop(closing.accept().unwrap());
    let mut failure = None;
    assert!(eventually(|| {
        failure = writer.take_failure();
        failure.is_some()
    }));
    let Some(RelayPublishError::Relays { failures }) = failure else {
        panic!("a relay that takes no link fails: {failure:?}");
    };
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].relay, closed);
    assert!(matches!(
        failures[0].cause,
        PublishCause::Link(LinkError::Handshake(_))
    ));
    assert_eq!(relay.events(), [event]);
}
