use campfire_common::PackageFingerprint;

use crate::harness::test_key::TestKey;
use crate::lobby_event::LobbyTag;
use crate::lobby_event::error::LobbyEventError;
use crate::lobby_event::lobby_line::LobbyLine;
use crate::lobby_event::lobby_presence::{LobbyPresence, PresenceFields};
use crate::lobby_event::presence_state::PresenceState;
use crate::main_key::MainKey;
use crate::nostr_event::NostrEvent;
use crate::nostr_event::error::TagError;
use crate::trimmed_text::error::TrimmedTextError;
use crate::trimmed_text::{ChatText, PlayerName};

const AT: u64 = 1_700_000_000;

fn mode() -> PackageFingerprint {
    PackageFingerprint::new([3; 32])
}

fn fields(name: Option<&str>) -> PresenceFields {
    PresenceFields {
        mode: mode(),
        state: PresenceState::Here,
        name: name.map(|name| PlayerName::new(name).unwrap()),
    }
}

/// The tags of `event`, each its name and its values.
fn tags(event: &NostrEvent) -> Vec<Vec<&str>> {
    (event.tags().iter())
        .map(|tag| tag.iter().map(String::as_str).collect())
        .collect()
}

/// An event of `kind`, `tags` and `content`, signed by the test's first player.
fn event(kind: u16, tags: Vec<Vec<String>>, content: &str) -> NostrEvent {
    let main = TestKey::client_signer(TestKey::of(1));
    NostrEvent::sign(&main, AT, kind, tags, content.to_owned())
}

/// The tags of a presence of the mode, here, expiring two minutes on, with `change` applied.
fn presence_tags(change: impl FnOnce(&mut Vec<Vec<String>>)) -> Vec<Vec<String>> {
    let mode = mode().to_string();
    let mut tags = vec![
        vec!["d".to_owned(), mode.clone()],
        vec!["f".to_owned(), mode],
        vec!["expiration".to_owned(), (AT + 120).to_string()],
        vec!["state".to_owned(), "here".to_owned()],
    ];
    change(&mut tags);
    tags
}

#[test]
fn a_presence_writes_its_fields_in_tags_and_lives_for_its_lifetime() {
    let main = TestKey::client_signer(TestKey::of(1));
    let presence = LobbyPresence::sign(&main, &fields(Some("Kassad")), AT);
    let mode = mode().to_string();
    let expires = (AT + 120).to_string();
    assert_eq!(
        tags(presence.event()),
        [
            vec!["d", &mode],
            vec!["f", &mode],
            vec!["expiration", &expires],
            vec!["state", "here"],
            vec!["name", "Kassad"],
        ]
    );
    assert_eq!(presence.event().kind(), 32_711);
    assert_eq!(presence.event().content(), "");
    assert_eq!(
        *presence.author(),
        MainKey::new(main.public_key().to_byte_array())
    );
    assert_eq!(presence.fields(), &fields(Some("Kassad")));
    // Here until it expires, 120 s on; one of a player who left is never here.
    assert!(presence.here(AT + 119));
    assert!(!presence.here(AT + 120));
    let gone = PresenceFields {
        state: PresenceState::Gone,
        ..fields(None)
    };
    let left = LobbyPresence::sign(&main, &gone, AT);
    assert!(!left.here(AT));
    assert_eq!(tags(left.event()).last().unwrap(), &["state", "gone"]);
    assert_eq!(left.fields().name, None);
    // Read back from its event, of a relay.
    let read = LobbyPresence::from_event(presence.event().clone()).unwrap();
    assert_eq!(read, presence);
}

#[test]
fn a_flawed_presence_is_refused() {
    let tag = |tag, error| LobbyEventError::Tag { tag, error };
    let cases = [
        (
            event(32_710, presence_tags(|_| {}), ""),
            LobbyEventError::WrongKind,
        ),
        // A `d` of another mode than its `f`.
        (
            event(
                32_711,
                presence_tags(|tags| tags[0][1] = "04".repeat(32)),
                "",
            ),
            tag(LobbyTag::Lobby, TagError::Malformed),
        ),
        (
            event(
                32_711,
                presence_tags(|tags| {
                    tags.remove(1);
                }),
                "",
            ),
            tag(LobbyTag::Mode, TagError::Missing),
        ),
        (
            event(
                32_711,
                presence_tags(|tags| tags[3][1] = "away".to_owned()),
                "",
            ),
            tag(LobbyTag::State, TagError::Malformed),
        ),
        (
            event(
                32_711,
                presence_tags(|tags| tags[2][1] = "0120".to_owned()),
                "",
            ),
            tag(LobbyTag::Expiration, TagError::Malformed),
        ),
        // A name untrimmed, past 32 characters, or twice.
        (
            event(
                32_711,
                presence_tags(|tags| tags.push(vec!["name".to_owned(), "a ".to_owned()])),
                "",
            ),
            tag(LobbyTag::Name, TagError::Malformed),
        ),
        (
            event(
                32_711,
                presence_tags(|tags| tags.push(vec!["name".to_owned(), "a".repeat(33)])),
                "",
            ),
            tag(LobbyTag::Name, TagError::Malformed),
        ),
        (
            event(
                32_711,
                presence_tags(|tags| {
                    tags.extend([1, 2].map(|_| vec!["name".to_owned(), "a".to_owned()]));
                }),
                "",
            ),
            tag(LobbyTag::Name, TagError::Repeated),
        ),
    ];
    for (event, error) in cases {
        assert_eq!(
            LobbyPresence::from_event(event.clone()),
            Err(error),
            "{event:?}"
        );
    }
    // A changed field breaks the id; the id rehashed, the signature.
    let signed = event(32_711, presence_tags(|_| {}), "");
    assert!(LobbyPresence::from_event(signed.clone()).is_ok());
    let mut changed = signed.clone();
    changed.created_at += 1;
    assert_eq!(
        LobbyPresence::from_event(changed),
        Err(LobbyEventError::WrongId)
    );
    let other = TestKey::client_signer(TestKey::of(2));
    let resigned = NostrEvent::sign(&other, AT, 32_711, presence_tags(|_| {}), String::new());
    let forged = NostrEvent {
        sig: resigned.sig,
        ..signed
    };
    assert_eq!(
        LobbyPresence::from_event(forged),
        Err(LobbyEventError::BadSignature)
    );
}

#[test]
fn a_line_holds_its_mode_and_its_text_and_refuses_one_of_no_line() {
    let main = TestKey::client_signer(TestKey::of(1));
    let text = ChatText::new("gg").unwrap();
    let line = LobbyLine::sign(&main, mode(), &text, AT);
    let mode_hex = mode().to_string();
    assert_eq!(tags(line.event()), [vec!["f", &mode_hex]]);
    assert_eq!(line.event().kind(), 22_711);
    assert_eq!(line.event().content(), "gg");
    assert_eq!(line.text(), &text);
    assert_eq!(line.mode(), mode());
    assert_eq!(
        *line.author(),
        MainKey::new(main.public_key().to_byte_array())
    );
    assert_eq!(LobbyLine::from_event(line.event().clone()).unwrap(), line);
    // A text untrimmed reads trimmed; one empty, past 255 characters or of a control character
    // is refused, as is a line of no mode.
    let mode_tag = || vec![vec!["f".to_owned(), mode().to_string()]];
    let read = LobbyLine::from_event(event(22_711, mode_tag(), " gg ")).unwrap();
    assert_eq!(read.text().as_str(), "gg");
    for (content, error) in [
        (" ", TrimmedTextError::Empty),
        (&"a".repeat(256), TrimmedTextError::TooLong),
        ("a\nb", TrimmedTextError::Control),
    ] {
        assert_eq!(
            LobbyLine::from_event(event(22_711, mode_tag(), content)),
            Err(LobbyEventError::Text(error))
        );
    }
    assert_eq!(
        LobbyLine::from_event(event(22_711, Vec::new(), "gg")),
        Err(LobbyEventError::Tag {
            tag: LobbyTag::Mode,
            error: TagError::Missing,
        })
    );
    assert_eq!(
        LobbyLine::from_event(event(32_711, mode_tag(), "gg")),
        Err(LobbyEventError::WrongKind)
    );
}
