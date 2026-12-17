use super::*;
use crate::harness::test_key::TestKey;

/// An event `nostr` 0.45.10 wrote, of kind 1 by the key `TestKey::of(11)`: tags of a quote, a NUL
/// and an empty value, and content of a quote, a backslash, a slash, the control characters
/// U+0001 and U+001F, each of JSON's short escapes, and the non-ASCII é, U+2028, an emoji and
/// U+007F, which JSON writes as they are.
const WRITTEN: &str = concat!(
    r#"{"id":"d3582d41501afc69cfcea44a5bf63df36c6f76c56f04e1dfd4ae8b29cb8f5aa8","#,
    r#""pubkey":"552c630b64b54bf50210c9e253d38bd4949c72e22873500f6285c2bede312a84","#,
    r#""created_at":1700000000,"kind":1,"tags":[["t","a\"b"],["e","x\u0000y",""]],"#,
    r#""content":"q\"b\\s/\u0001\u001f\t\n\r\b\f"#,
    "é\u{2028}😀\u{7f}",
    r#"","sig":"0d9ef097e9ed7c9110df93845f3dbdeba1fbf0c63fd0faca27a54bb15b006284cbab9be8f2c0"#,
    r#"250175bb0db69e97ffbb1389afae424bb032acf61319a02eac99"}"#,
);

#[test]
fn an_event_nostr_wrote_reads_back_in_its_spelling_with_its_id_and_signature() {
    let event = NostrEvent::parse(WRITTEN).unwrap();
    assert_eq!(event.json(), WRITTEN);
    // Its serde is its JSON's, as a relay's message nests it.
    assert_eq!(Json::parse::<NostrEvent>(WRITTEN).unwrap(), event);
    assert_eq!(Json::write(&[&event]), format!("[{WRITTEN}]"));
    assert!(event.id_holds());
    assert!(event.signature_holds());
    assert_eq!(
        event.pubkey,
        Bytes32::new(TestKey::of(11).x_only_public_key().0.serialize())
    );
    assert_eq!((event.created_at, event.kind), (1_700_000_000, 1));
    let tags = [&["t", "a\"b"][..], &["e", "x\u{0}y", ""]];
    let tags: Vec<Vec<String>> = tags
        .iter()
        .map(|tag| tag.iter().map(|&value| value.to_owned()).collect())
        .collect();
    assert_eq!(event.tags, tags);
    let content = "q\"b\\s/\u{1}\u{1f}\t\n\r\u{8}\u{c}é\u{2028}😀\u{7f}";
    assert_eq!(event.content, content);

    // The same fields signed again hash to the same id, and a signature of their own holds.
    let signer = TestKey::signer(TestKey::of(11));
    let again = NostrEvent::sign(
        &signer,
        1_700_000_000,
        1,
        event.tags.clone(),
        content.into(),
    );
    assert_eq!(again.id, event.id);
    assert!(again.signature_holds());

    // Each field the id hashes moves it, and a signature over another id holds no more.
    let moved = [
        NostrEvent {
            created_at: 1,
            ..event.clone()
        },
        NostrEvent {
            kind: 2,
            ..event.clone()
        },
        NostrEvent {
            tags: vec![],
            ..event.clone()
        },
        NostrEvent {
            content: String::new(),
            ..event.clone()
        },
    ];
    for changed in &moved {
        assert!(!changed.id_holds(), "{changed:?}");
    }
    let other = NostrEvent::sign(&signer, 1, 1, Vec::new(), String::new());
    let resigned = NostrEvent {
        id: other.id,
        ..event.clone()
    };
    assert!(!resigned.signature_holds());
    // A key that is no curve point verifies nothing.
    let pointless = NostrEvent {
        pubkey: Bytes32::new([0; 32]),
        ..event
    };
    assert!(!pointless.signature_holds());
}

#[test]
fn what_is_no_event_is_malformed_and_a_field_out_of_its_format_invalid() {
    // An uppercase id still reads, as its spelling is the caller's to check.
    let upper = WRITTEN.replace("d3582d41", "D3582D41");
    assert_eq!(NostrEvent::parse(&upper).unwrap().json(), WRITTEN);
    let malformed = [
        "[".to_owned(),
        "{}".to_owned(),
        WRITTEN.replace("\"kind\":1", "\"kind\":70000"),
        WRITTEN.replace("\"created_at\":1700000000", "\"created_at\":-1"),
        WRITTEN.replace("\"content\":", "\"content\":1,\"x\":"),
        WRITTEN.replacen(",\"kind\":1", ",\"kind\":1,\"kind\":1", 1),
    ];
    for json in malformed {
        assert_eq!(
            NostrEvent::parse(&json),
            Err(EventError::Malformed),
            "{json}"
        );
    }
    let sig_at = WRITTEN.find("\"sig\":\"").unwrap() + 7;
    let invalid = [
        WRITTEN.replace("d3582d41", "d3582d4"),
        WRITTEN.replace("552c630b", "552c630g"),
        format!("{}0\"}}", &WRITTEN[..WRITTEN.len() - 2]),
        format!("{}é{}", &WRITTEN[..sig_at], &WRITTEN[sig_at + 2..]),
        WRITTEN.replace("[\"t\",\"a\\\"b\"]", "[]"),
    ];
    for json in invalid {
        assert_eq!(NostrEvent::parse(&json), Err(EventError::Invalid), "{json}");
    }
}
