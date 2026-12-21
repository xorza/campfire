use std::error::Error as StdError;

use secp256k1::Keypair;

use super::*;
use crate::harness::test_key::TestKey;
use crate::nostr_event::error::EventError;

fn main_key() -> Keypair {
    TestKey::of(11)
}

fn terms() -> DelegationTerms {
    DelegationTerms {
        session_key: TestKey::public(&TestKey::of(21)),
        server_key: PublicKey::from_bytes(&[41; 32]).unwrap(),
        session_id: SessionId::new([31; 32]),
        seed_contribution: SeedContribution::new([51; 32]),
        expiration: TestKey::NOW + 86_400,
        name: None,
    }
}

fn signed() -> Delegation {
    TestKey::delegation(main_key(), &terms())
}

/// The JSON of an event of `kind` with `tags`, signed by the main key.
fn event(kind: u16, tags: Vec<Vec<String>>) -> String {
    let main = TestKey::signer(main_key());
    NostrEvent::sign(&main, TestKey::NOW, kind, tags, String::new()).json()
}

/// The delegation's tags as `(name, value)`, with `change` applied.
fn tags(change: impl FnOnce(&mut Vec<Vec<String>>)) -> Vec<Vec<String>> {
    let mut tags = vec![
        vec![
            DelegationTag::SessionKey.name().to_owned(),
            Bytes32::new(terms().session_key.to_bytes()).to_string(),
        ],
        vec![DelegationTag::ServerKey.name().to_owned(), "29".repeat(32)],
        vec![DelegationTag::SessionId.name().to_owned(), "1f".repeat(32)],
        vec![
            DelegationTag::SeedContribution.name().to_owned(),
            "33".repeat(32),
        ],
        vec![
            DelegationTag::Expiration.name().to_owned(),
            "1700086400".to_owned(),
        ],
    ];
    change(&mut tags);
    tags
}

/// A `name` tag of `text`.
fn name(text: &str) -> Vec<String> {
    vec![DelegationTag::Name.name().to_owned(), text.to_owned()]
}

#[test]
fn a_signed_delegation_reads_back_its_terms() {
    let delegation = signed();
    assert_eq!(delegation.terms(), &terms());
    assert_eq!(
        delegation.main_key(),
        &MainKey::new(TestKey::public(&main_key()).to_bytes())
    );

    // The event is of the delegation kind, with one tag per term in hex or decimal ([41; 32] is
    // 0x29 each, [31; 32] is 0x1f each, [51; 32] is 0x33 each) and no content; its id is the
    // chain root.
    let parsed = NostrEvent::parse(delegation.json()).unwrap();
    assert_eq!(parsed.kind, 22_710);
    assert_eq!(parsed.created_at, TestKey::NOW);
    assert_eq!(parsed.tags, tags(|_| ()));
    assert_eq!(parsed.content, "");
    assert_eq!(delegation.chain_root().as_bytes(), parsed.id.as_bytes());
    assert_eq!(Delegation::parse(delegation.json()), Ok(delegation.clone()));

    // The same tags built by hand give the same event, the one `nostr` 0.45.10 wrote of these
    // terms, byte for byte.
    assert_eq!(event(KIND, tags(|_| ())), delegation.json());
    assert_eq!(delegation.json(), NOSTR_WROTE);
}

/// The delegation of `terms` by `main_key` at `TestKey::NOW`, as `nostr` 0.45.10 wrote it.
const NOSTR_WROTE: &str = concat!(
    r#"{"id":"d2a0e5f3d1390731fccd9db46251486f9e6a05e89c1bc3a6a818420385c18334","#,
    r#""pubkey":"552c630b64b54bf50210c9e253d38bd4949c72e22873500f6285c2bede312a84","#,
    r#""created_at":1700000000,"kind":22710,"tags":[["session_key","#,
    r#""d793631af7aa0e709439dd47fc001acd0b0727670b6670ea528ac83cb0127f4a"],["server_key","#,
    r#""2929292929292929292929292929292929292929292929292929292929292929"],["session_id","#,
    r#""1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f"],["seed_contribution","#,
    r#""3333333333333333333333333333333333333333333333333333333333333333"],["expiration","#,
    r#""1700086400"]],"content":"","sig":"c4b5bee89c7a5b1a98a2c1bdb04b8f84102bdca51a603dba239c35"#,
    r#"a223790479c200800035f301d473bd00aeace7d3ada2bcade88e542d654432fac0a0b7fac2"}"#,
);

#[test]
fn a_flawed_delegation_is_refused() {
    let json = signed().json().to_owned();
    // The signature's first hex digit, moved to its next digit: still hex, no longer the signature.
    let forge = |json: &str| {
        let sig_at = json.find("\"sig\":\"").unwrap() + "\"sig\":\"".len();
        let mut forged = json.to_owned().into_bytes();
        forged[sig_at] = if forged[sig_at] == b'0' { b'1' } else { b'0' };
        String::from_utf8(forged).unwrap()
    };
    let forged = forge(&json);

    // A delegation with no other tag and no content is far below the most bytes one holds, and
    // one padded past it by a tag of its own is refused before it is read.
    assert!(json.len() < Delegation::MAX_JSON / 4, "{}", json.len());
    let pad = |tags: &mut Vec<Vec<String>>| {
        tags.push(vec!["pad".to_owned(), "x".repeat(Delegation::MAX_JSON)]);
    };
    // Text that is no event: an error of the kind `Malformed`, which the delegation's keeps as its
    // source, as it keeps one of the kind `Invalid`.
    let malformed = || DelegationError::NotEvent(EventError::Malformed);
    // The same event in another spelling: whitespace, another key order, an escape where none is
    // needed; the id's hex in uppercase is no event's.
    let id = signed().id().to_string();
    let sig_field = &json[json.find(",\"sig\"").unwrap()..json.len() - 1];
    let sig_first = format!(
        "{{{},{}}}",
        &sig_field[1..],
        &json[1..json.len() - 1 - sig_field.len()]
    );
    let not_event = Delegation::parse("not JSON").unwrap_err();
    assert!(StdError::source(&not_event).is_some());
    let cases = [
        (event(KIND, tags(pad)), DelegationError::TooLong),
        ("not JSON".to_owned(), malformed()),
        ("{}".to_owned(), malformed()),
        (
            json.replace(&id, &id[1..]),
            DelegationError::NotEvent(EventError::Invalid),
        ),
        (
            json.replace("\"content\":\"\"", "\"content\":\"x\""),
            DelegationError::WrongId,
        ),
        (forged, DelegationError::BadSignature),
        (json.replacen(',', ", ", 1), DelegationError::NotCanonical),
        (format!("{json}\n"), DelegationError::NotCanonical),
        // A key no event holds, which a reader takes and its spelling drops.
        (
            json.replacen('{', "{\"x\":1,", 1),
            DelegationError::NotCanonical,
        ),
        (sig_first, DelegationError::NotCanonical),
        (
            json.replace("\"kind\"", "\"\\u006bind\""),
            DelegationError::NotCanonical,
        ),
        (
            json.replace(&id, &id.to_uppercase()),
            DelegationError::NotEvent(EventError::Invalid),
        ),
        // The cheapest check refuses first: a forged signature on an event of another kind or of a
        // tag missing is refused by those, and one on an event of a key that is no point by the
        // signature, as a key's point is checked last.
        (forge(&event(1, tags(|_| ()))), DelegationError::WrongKind),
        (
            forge(&event(KIND, tags(|tags| drop(tags.remove(0))))),
            DelegationError::MissingTag(DelegationTag::SessionKey),
        ),
        (
            forge(&event(KIND, tags(|tags| tags[0][1] = "00".repeat(32)))),
            DelegationError::BadSignature,
        ),
        (event(1, tags(|_| ())), DelegationError::WrongKind),
        (
            event(KIND, tags(|tags| drop(tags.remove(0)))),
            DelegationError::MissingTag(DelegationTag::SessionKey),
        ),
        (
            event(KIND, tags(|tags| drop(tags.remove(1)))),
            DelegationError::MissingTag(DelegationTag::ServerKey),
        ),
        (
            event(KIND, tags(|tags| drop(tags.remove(2)))),
            DelegationError::MissingTag(DelegationTag::SessionId),
        ),
        (
            event(KIND, tags(|tags| drop(tags.remove(3)))),
            DelegationError::MissingTag(DelegationTag::SeedContribution),
        ),
        (
            event(KIND, tags(|tags| drop(tags.remove(4)))),
            DelegationError::MissingTag(DelegationTag::Expiration),
        ),
        (
            event(KIND, tags(|tags| tags.push(tags[1].clone()))),
            DelegationError::RepeatedTag(DelegationTag::ServerKey),
        ),
        (
            event(KIND, tags(|tags| tags[4].push("1".to_owned()))),
            DelegationError::MalformedTag(DelegationTag::Expiration),
        ),
        (
            event(KIND, tags(|tags| tags[4][1] = "soon".to_owned())),
            DelegationError::MalformedTag(DelegationTag::Expiration),
        ),
        // A sign or a leading zero is not the one decimal spelling, which `parse` would take.
        (
            event(KIND, tags(|tags| tags[4][1] = "+1700086400".to_owned())),
            DelegationError::MalformedTag(DelegationTag::Expiration),
        ),
        (
            event(KIND, tags(|tags| tags[4][1] = "01700086400".to_owned())),
            DelegationError::MalformedTag(DelegationTag::Expiration),
        ),
        (
            event(
                KIND,
                tags(|tags| tags[4][1] = "18446744073709551616".to_owned()),
            ),
            DelegationError::MalformedTag(DelegationTag::Expiration),
        ),
        // 0x00…00 and 0x03…03 are not the x coordinate of a curve point.
        (
            event(KIND, tags(|tags| tags[0][1] = "00".repeat(32))),
            DelegationError::MalformedTag(DelegationTag::SessionKey),
        ),
        (
            event(KIND, tags(|tags| tags[1][1] = "03".repeat(32))),
            DelegationError::MalformedTag(DelegationTag::ServerKey),
        ),
        (
            event(KIND, tags(|tags| tags[1][1] = "29".repeat(31))),
            DelegationError::MalformedTag(DelegationTag::ServerKey),
        ),
        // Uppercase is not the one spelling Nostr writes.
        (
            event(KIND, tags(|tags| tags[2][1] = "1F".repeat(32))),
            DelegationError::MalformedTag(DelegationTag::SessionId),
        ),
        (
            event(KIND, tags(|tags| tags[3][1] = "33".repeat(33))),
            DelegationError::MalformedTag(DelegationTag::SeedContribution),
        ),
        (
            event(KIND, tags(|tags| tags[3].push("33".repeat(32)))),
            DelegationError::MalformedTag(DelegationTag::SeedContribution),
        ),
        (
            event(KIND, tags(|tags| tags.push(tags[3].clone()))),
            DelegationError::RepeatedTag(DelegationTag::SeedContribution),
        ),
        // A name its player could not have set: untrimmed, past 32 characters, of a control
        // character, of no value, or twice.
        (
            event(KIND, tags(|tags| tags.push(name(" Kassad")))),
            DelegationError::MalformedTag(DelegationTag::Name),
        ),
        (
            event(KIND, tags(|tags| tags.push(name(&"a".repeat(33))))),
            DelegationError::MalformedTag(DelegationTag::Name),
        ),
        (
            event(KIND, tags(|tags| tags.push(name("a\tb")))),
            DelegationError::MalformedTag(DelegationTag::Name),
        ),
        (
            event(KIND, tags(|tags| tags.push(vec!["name".to_owned()]))),
            DelegationError::MalformedTag(DelegationTag::Name),
        ),
        (
            event(KIND, tags(|tags| tags.extend([name("a"), name("b")]))),
            DelegationError::RepeatedTag(DelegationTag::Name),
        ),
    ];
    for (json, error) in cases {
        assert_eq!(Delegation::parse(&json), Err(error), "{json}");
    }

    // Other tags and a content change nothing but the id.
    let extra = event(
        KIND,
        tags(|tags| tags.push(vec!["t".to_owned(), "x".to_owned()])),
    );
    assert_eq!(Delegation::parse(&extra).unwrap().terms(), &terms());
    // A name reads back as its player signed it, the tag after the terms'; of 32 characters too.
    for text in ["Kassad", &"é".repeat(32)] {
        let named = DelegationTerms {
            name: Some(PlayerName::new(text).unwrap()),
            ..terms()
        };
        let delegation = TestKey::delegation(main_key(), &named);
        assert_eq!(delegation.terms(), &named);
        let event = NostrEvent::parse(delegation.json()).unwrap();
        assert_eq!(event.tags().last(), Some(&name(text)));
        assert_eq!(event.tags().len(), 6);
    }
}

#[test]
fn the_main_key_signs_the_seed_contribution() {
    // Another contribution in the JSON changes the event's hash, so the id no longer matches, and
    // with the id recomputed, the signature no longer holds.
    let json = signed().json().to_owned();
    let other = "34".repeat(32);
    let changed = json.replace(&"33".repeat(32), &other);
    assert_eq!(Delegation::parse(&changed), Err(DelegationError::WrongId));
    let signed = NostrEvent::parse(&json).unwrap();
    let main = TestKey::signer(main_key());
    let changed_tags = tags(|tags| tags[3][1] = other);
    let rehashed = NostrEvent::sign(&main, signed.created_at, KIND, changed_tags, String::new());
    let resigned = NostrEvent {
        sig: signed.sig,
        ..rehashed
    };
    assert_eq!(
        Delegation::parse(&resigned.json()),
        Err(DelegationError::BadSignature)
    );
}
