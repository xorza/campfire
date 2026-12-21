use std::num::{NonZeroU32, NonZeroUsize};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use campfire_common::{PackageFingerprint, TlsKey, Version};
use campfire_protocol::internals::TestKey;
use campfire_protocol::{
    ChatText, Entropy, ListingFields, ListingPhase, ListingTag, LobbyLine, NostrEvent, NostrWriter,
    ServerListing, SessionId, Signer,
};

use crate::nostr_filter::{NostrFilter, TagFilter};
use crate::relay_reader::RelayReader;
use crate::relay_writer::RelayWriter;
use crate::test_relay::TestRelay;

/// How long a test waits for the relays' workers.
const WAIT: Duration = Duration::from_secs(1);

pub(crate) fn now() -> u64 {
    (SystemTime::now().duration_since(UNIX_EPOCH))
        .unwrap()
        .as_secs()
}

/// The listing of session `session` of the mode `mode`, `open` player slots open of 2.
pub(crate) fn listing(
    server: &Signer,
    session: u8,
    mode: u8,
    open: u16,
    created_at: u64,
) -> NostrEvent {
    let fields = ListingFields {
        session_id: SessionId::new([session; 32]),
        address: "127.0.0.1:7000".parse().unwrap(),
        tls_key: TlsKey::new([9; 32]),
        tick_hz: NonZeroU32::new(30).unwrap(),
        release: Version::new(0, 1, 0),
        mode: PackageFingerprint::new([mode; 32]),
        map: "lane".parse().unwrap(),
        player_slots: 2,
        open,
        phase: ListingPhase::Waiting,
        roster: Vec::new(),
    };
    ServerListing::sign(server, &fields, created_at)
        .event()
        .clone()
}

/// Waits until `done` holds, at most `WAIT`; whether it did.
pub(crate) fn eventually(mut done: impl FnMut() -> bool) -> bool {
    let until = Instant::now() + WAIT;
    while Instant::now() < until {
        if done() {
            return true;
        }
        thread::sleep(Duration::from_millis(2));
    }
    done()
}

#[test]
fn a_writer_publishes_its_newest_event_and_a_newer_listing_takes_the_last_one_s_place() {
    let relay = TestRelay::start();
    let writer = RelayWriter::start(
        vec![relay.url().clone()],
        NonZeroUsize::MIN,
        Entropy::Fixed(3),
    );
    let server = TestKey::server_signer();
    let first = listing(&server, 1, 1, 2, now());
    writer.give(first.clone());
    assert!(eventually(|| relay.events() == [first.clone()]));
    // A second second's listing of the session, one player slot taken.
    let second = listing(&server, 1, 1, 1, now() + 1);
    writer.give(second.clone());
    assert!(eventually(|| relay.events() == [second.clone()]));
    assert!(writer.take_failure().is_none());
}

#[test]
fn a_reader_holds_the_events_its_filter_takes_from_each_relay_held_before_and_after() {
    let [held_by_a, then_b] = [TestRelay::start(), TestRelay::start()];
    let server = TestKey::server_signer();
    let other = TestKey::signer(TestKey::of(12));
    // A listing the first relay holds before the reader subscribes; the second takes one of the
    // mode and one of another after.
    let before = listing(&server, 1, 1, 2, now());
    let writer_a = RelayWriter::start(
        vec![held_by_a.url().clone()],
        NonZeroUsize::MIN,
        Entropy::Fixed(3),
    );
    writer_a.give(before.clone());
    assert!(eventually(|| held_by_a.events().len() == 1));
    let mode = PackageFingerprint::new([1; 32]).to_string();
    let filter = NostrFilter {
        kinds: vec![ServerListing::KIND, LobbyLine::KIND],
        tags: vec![TagFilter::new(ListingTag::Mode.name(), vec![mode])],
    };
    let mut reader = RelayReader::start(
        vec![held_by_a.url().clone(), then_b.url().clone()],
        &filter,
        Entropy::Fixed(3),
    );
    let mut read = Vec::new();
    assert!(eventually(|| {
        reader.drain(&mut read);
        read.len() == 1
    }));
    assert_eq!(read, std::slice::from_ref(&before));
    let after = listing(&other, 2, 1, 1, now());
    let other_mode = listing(&other, 3, 2, 1, now());
    let writer_b = RelayWriter::start(
        vec![then_b.url().clone()],
        NonZeroUsize::MIN,
        Entropy::Fixed(3),
    );
    writer_b.give(other_mode);
    assert!(eventually(|| then_b.events().len() == 1));
    writer_b.give(after.clone());
    assert!(eventually(|| {
        reader.drain(&mut read);
        read.len() == 2
    }));
    assert_eq!(read, [before.clone(), after.clone()]);
    // An ephemeral line is passed on, and the relay holds it not.
    let said = ChatText::new("gg").unwrap();
    let line = LobbyLine::sign(&other, PackageFingerprint::new([1; 32]), &said, now());
    writer_b.give(line.event().clone());
    assert!(eventually(|| {
        reader.drain(&mut read);
        read.len() == 3
    }));
    assert_eq!(read, [before, after, line.event().clone()]);
    assert_eq!(then_b.events().len(), 2);
    assert_eq!(reader.dropped(), 0);
}
