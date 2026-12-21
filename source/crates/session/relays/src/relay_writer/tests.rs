use std::net::{Ipv4Addr, TcpListener};

use campfire_protocol::internals::TestKey;
use campfire_threads::internals::Spin;

use super::*;
use crate::error::LinkError;
use crate::test_relay::TestRelay;
use crate::tests::{listing, now};

/// A listener that takes connections and answers none, and its URL.
fn silent() -> (TcpListener, RelayUrl) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap())
        .parse()
        .unwrap();
    (listener, url)
}

#[test]
fn a_relay_takes_an_event_it_holds_one_in_the_place_of_and_refuses_one_that_expired() {
    let relay = TestRelay::start();
    let mut sender = RelaySender {
        url: relay.url().clone(),
        link: None,
        tls: RelayTls::new(),
        entropy: Entropy::Fixed(3),
    };
    let server = TestKey::server_signer();
    // One reading of the clock dates both listings, so the newer is a second newer whatever
    // second the test runs across.
    let at = now();
    let newer = listing(&server, 1, 1, 1, at + 1);
    assert!(sender.send(&newer).is_ok());
    assert!(sender.link.is_some());
    // An older listing of the session: the relay holds the newer in its place, and says
    // `duplicate:`, which the writer counts as taken.
    let older = listing(&server, 1, 1, 2, at);
    assert!(sender.send(&older).is_ok());
    // An event that expired: refused with the relay's reason, its link closed for the next.
    let tags = vec![vec!["expiration".to_owned(), (at - 10).to_string()]];
    let expired = NostrEvent::sign(&server, at - 20, 1, tags, String::new());
    let refused = sender.send(&expired);
    assert!(
        matches!(&refused, Err(PublishCause::Refused(reason)) if reason == "invalid: event expired"),
        "{refused:?}"
    );
    assert!(sender.link.is_none());
    assert_eq!(relay.events(), [newer]);
}

#[test]
fn a_writer_to_a_relay_that_opens_no_link_fails_on_it_alone() {
    let relay = TestRelay::start();
    // A host that takes the connection and closes it before the WebSocket's handshake answers;
    // not a port nothing listens on, which Windows retries for 2 s before it refuses.
    let (closing, closed) = silent();
    let writer = RelayWriter::start(
        vec![closed.clone(), relay.url().clone()],
        NonZeroUsize::MIN,
        Entropy::Fixed(3),
    );
    let event = listing(&TestKey::server_signer(), 1, 1, 2, now());
    writer.give(event.clone());
    drop(closing.accept().unwrap());
    let mut failure = None;
    Spin::until("the closed relay's failure", || {
        failure = writer.take_failure();
        failure.is_some()
    });
    let RelayPublishError { failures } = failure.unwrap();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].relay, closed);
    assert!(matches!(
        failures[0].cause,
        PublishCause::Link(LinkError::Handshake(_))
    ));
    Spin::until("the live relay holds the listing", || {
        relay.events() == [event.clone()]
    });
    // Each failure is taken once.
    assert!(writer.take_failure().is_none());
}

#[test]
fn a_relay_that_never_answers_holds_back_no_other() {
    // The silent relay is first: a writer that sent to its relays in turn would wait out its
    // handshake, `WAIT`, before the live relay.
    let relay = TestRelay::start();
    let (listener, silent) = silent();
    let writer = RelayWriter::start(
        vec![silent, relay.url().clone()],
        NonZeroUsize::MIN,
        Entropy::Fixed(3),
    );
    let event = listing(&TestKey::server_signer(), 1, 1, 2, now());
    let given = Instant::now();
    writer.give(event.clone());
    let held = listener.accept().unwrap();
    Spin::until("the live relay holds the listing", || {
        relay.events() == [event.clone()]
    });
    let waited = given.elapsed();
    assert!(waited < RelayWriter::WAIT, "{waited:?}");
    assert!(writer.take_failure().is_none());
    // The silent relay's link ends, so the writer's close waits on no handshake.
    drop(held);
}
