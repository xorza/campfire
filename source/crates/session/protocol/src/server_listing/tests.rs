use std::num::NonZeroU32;

use campfire_common::{DeclaredName, PackageFingerprint, TlsKey, Version};

use crate::harness::test_key::TestKey;
use crate::main_key::MainKey;
use crate::nostr_event::NostrEvent;
use crate::nostr_event::error::{EventError, TagError};
use crate::server_listing::error::ListingError;
use crate::server_listing::listed_slot::{ListedSlot, SlotHolder};
use crate::server_listing::listing_phase::ListingPhase;
use crate::server_listing::listing_tag::ListingTag;
use crate::server_listing::{ListingFields, ServerListing};
use crate::session_id::SessionId;
use crate::trimmed_text::PlayerName;

fn fields() -> ListingFields {
    ListingFields {
        session_id: SessionId::new([7; 32]),
        address: "203.0.113.5:7000".parse().unwrap(),
        tls_key: TlsKey::new([9; 32]),
        tick_hz: NonZeroU32::new(30).unwrap(),
        release: Version::new(0, 1, 0),
        mode: PackageFingerprint::new([3; 32]),
        map: "tournament_desert".parse().unwrap(),
        player_slots: 4,
        open: 1,
        phase: ListingPhase::Waiting,
        roster: vec![
            ListedSlot {
                player_slot: 0,
                holder: SlotHolder::Player {
                    main: MainKey::new([5; 32]),
                    name: Some(PlayerName::new("Kassad").unwrap()),
                },
            },
            ListedSlot {
                player_slot: 1,
                holder: SlotHolder::Bot {
                    name: Some(DeclaredName::new("hard").unwrap()),
                },
            },
            ListedSlot {
                player_slot: 3,
                holder: SlotHolder::Player {
                    main: MainKey::new([6; 32]),
                    name: None,
                },
            },
        ],
    }
}

/// The tags of `event`, each its name and its values.
fn tags(event: &NostrEvent) -> Vec<Vec<&str>> {
    (event.tags.iter())
        .map(|tag| tag.iter().map(String::as_str).collect())
        .collect()
}

#[test]
fn a_listing_writes_each_field_in_its_tag_and_reads_back_from_its_json() {
    let server = TestKey::server_signer();
    let listing = ServerListing::sign(&server, &fields(), 1_700_000_000);
    let hex = |byte: &str| byte.repeat(32);
    let (session, mode, tls) = (hex("07"), hex("03"), hex("09"));
    let (first, second) = (hex("05"), hex("06"));
    // A listing of a session still waiting expires 600 s after it is signed.
    assert_eq!(
        tags(listing.event()),
        [
            vec!["d", session.as_str()],
            vec!["f", mode.as_str()],
            vec!["expiration", "1700000600"],
            vec!["address", "203.0.113.5:7000"],
            vec!["tls_key", tls.as_str()],
            vec!["tick_hz", "30"],
            vec!["release", "0.1.0"],
            vec!["map", "tournament_desert"],
            vec!["player_slots", "4"],
            vec!["open", "1"],
            vec!["phase", "waiting"],
            vec!["player", "0", first.as_str(), "Kassad"],
            vec!["bot", "1", "hard"],
            vec!["player", "3", second.as_str()],
        ]
    );
    assert_eq!(listing.event().kind(), 32_710);
    assert_eq!(listing.event().created_at(), 1_700_000_000);
    assert_eq!(listing.event().content, "");
    assert_eq!(*listing.server_key(), server.public_key());
    assert_eq!(*listing.fields(), fields());
    assert_eq!(listing.expires_at(), 1_700_000_600);
    let read = ServerListing::parse(&listing.event().json()).unwrap();
    assert_eq!(read, listing);
    // Live through its last second before the expiry, and no more from it.
    assert!(listing.live(1_700_000_599));
    assert!(!listing.live(1_700_000_600));
    // A playing session's listing and an ended one's live as long, as a relay refuses an event
    // that expired as it comes; each phase writes its name.
    for (phase, name) in [
        (ListingPhase::Playing, "playing"),
        (ListingPhase::Ended, "ended"),
    ] {
        let fields = ListingFields {
            phase,
            open: 0,
            ..fields()
        };
        let signed = ServerListing::sign(&server, &fields, 1_700_000_000);
        assert_eq!(signed.expires_at(), 1_700_000_600);
        assert_eq!(signed.event().tag("phase"), Ok(name));
        assert_eq!(signed.fields().phase, phase);
        assert_ne!(signed.event().id(), listing.event().id());
    }
}

#[test]
fn an_event_that_is_no_listing_is_refused_by_what_it_breaks() {
    let server = TestKey::server_signer();
    let listing = ServerListing::sign(&server, &fields(), 1_700_000_000);
    // Tags signed by the server, each changed from the listing's.
    let signed = |tags: Vec<Vec<String>>, kind: u16| {
        NostrEvent::sign(&server, 1_700_000_000, kind, tags, String::new())
    };
    let with = |name: &str, value: Option<&str>| -> Vec<Vec<String>> {
        let mut tags: Vec<Vec<String>> = (listing.event().tags.iter())
            .filter(|tag| tag[0] != name)
            .cloned()
            .collect();
        if let Some(value) = value {
            tags.push(vec![name.to_owned(), value.to_owned()]);
        }
        tags
    };
    let refused = |event: NostrEvent| ServerListing::from_event(event).unwrap_err();
    assert_eq!(
        refused(signed(listing.event().tags.clone(), 1)),
        ListingError::WrongKind
    );
    let tag = |tag, error| ListingError::Tag { tag, error };
    assert_eq!(
        refused(signed(with("map", None), ServerListing::KIND)),
        tag(ListingTag::Map, TagError::Missing)
    );
    let mut twice = listing.event().tags.clone();
    twice.push(vec!["open".to_owned(), "2".to_owned()]);
    assert_eq!(
        refused(signed(twice, ServerListing::KIND)),
        tag(ListingTag::Open, TagError::Repeated)
    );
    // A tick rate of 0, a decimal of a leading zero, a phase of no name and a count past 16
    // bits are malformed.
    let malformed = [
        ("tick_hz", "0", ListingTag::TickHz),
        ("open", "02", ListingTag::Open),
        ("phase", "over", ListingTag::Phase),
        ("player_slots", "65536", ListingTag::PlayerSlots),
        ("address", "203.0.113.5", ListingTag::Address),
    ];
    for (name, value, listing_tag) in malformed {
        assert_eq!(
            refused(signed(with(name, Some(value)), ServerListing::KIND)),
            tag(listing_tag, TagError::Malformed),
            "{name}"
        );
    }
    assert_eq!(
        refused(signed(with("open", Some("5")), ServerListing::KIND)),
        ListingError::PastSlots {
            held: 3,
            open: 5,
            player_slots: 4
        }
    );

    // A holder of a slot of no number, of a key in uppercase or short, of a name untrimmed or
    // past 32 characters, of a bot's name of no declared name, or of a value too many, is
    // malformed; one past the session's slots, or not after the last one named, is refused.
    let key = "ab".repeat(32);
    let roster = |holders: &[&[&str]]| {
        let mut tags = with("player", None);
        tags.retain(|tag| tag[0] != "bot");
        tags.extend(
            holders
                .iter()
                .map(|holder| holder.iter().map(|&value| value.to_owned()).collect()),
        );
        signed(tags, ServerListing::KIND)
    };
    let upper = key.to_uppercase();
    let long = "a".repeat(33);
    let malformed: [&[&str]; 8] = [
        &["player", "x", &key],
        &["player", "01", &key],
        &["player", "0", &upper],
        &["player", "0", &key[2..]],
        &["player", "0", &key, " Kassad"],
        &["player", "0", &key, &long],
        &["bot", "0", "Hard AI"],
        &["bot", "0", "hard", "easy"],
    ];
    for holder in malformed {
        let kind = if holder[0] == "player" {
            ListingTag::Player
        } else {
            ListingTag::Bot
        };
        assert_eq!(
            refused(roster(&[holder])),
            tag(kind, TagError::Malformed),
            "{holder:?}"
        );
    }
    assert_eq!(
        refused(roster(&[&["bot", "4"]])),
        ListingError::HolderPastSlots {
            player_slot: 4,
            player_slots: 4
        }
    );
    assert_eq!(
        refused(roster(&[&["bot", "2"], &["player", "2", &key]])),
        ListingError::HolderOutOfOrder { player_slot: 2 }
    );
    assert_eq!(
        refused(roster(&[&["bot", "2"], &["player", "1", &key]])),
        ListingError::HolderOutOfOrder { player_slot: 1 }
    );
    // Four held and the listing's one open, of four, are refused.
    let crowded = roster(&[
        &["player", "0", &key],
        &["bot", "1"],
        &["bot", "2"],
        &["player", "3", &key],
    ]);
    assert_eq!(
        refused(crowded),
        ListingError::PastSlots {
            held: 4,
            open: 1,
            player_slots: 4
        }
    );
    // A listing of no holder lists none.
    let empty = ServerListing::from_event(roster(&[])).unwrap();
    assert_eq!(empty.fields().roster, []);
    // A field changed after the signature moves the id off the hash; an id signed by another
    // key holds no signature.
    let mut changed = listing.event().clone();
    changed.tags[9][1] = "0".to_owned();
    assert_eq!(refused(changed), ListingError::WrongId);
    let other = NostrEvent::sign(
        &TestKey::signer(TestKey::of(11)),
        1_700_000_000,
        ServerListing::KIND,
        listing.event().tags.clone(),
        String::new(),
    );
    let forged = NostrEvent {
        pubkey: listing.event().pubkey,
        ..other
    };
    assert_eq!(refused(forged), ListingError::WrongId);
    let resigned = NostrEvent {
        sig: other.sig,
        ..listing.event().clone()
    };
    assert_eq!(refused(resigned), ListingError::BadSignature);
    // The cheapest check refuses first: the listing changed to another kind, or to a tag missing,
    // holds no id, and is refused by its kind or by its tag.
    let unsigned = |kind, tags| NostrEvent {
        kind,
        tags,
        ..listing.event().clone()
    };
    assert_eq!(
        refused(unsigned(1, listing.event().tags.clone())),
        ListingError::WrongKind
    );
    assert_eq!(
        refused(unsigned(ServerListing::KIND, with("map", None))),
        tag(ListingTag::Map, TagError::Missing)
    );
    assert_eq!(
        ServerListing::parse("{}"),
        Err(ListingError::NotEvent(EventError::Malformed))
    );
}
