use campfire_codec::Json;
use campfire_protocol::internals::TestKey;
use campfire_protocol::{EventId, NostrEvent};

use crate::relay_message::{MaybeRelayMessage, RelayMessage};

fn read(text: &str) -> Option<RelayMessage> {
    Json::parse::<MaybeRelayMessage>(text).unwrap().0
}

#[test]
fn a_relay_s_message_reads_by_its_type_and_one_of_another_type_reads_as_none() {
    let event = NostrEvent::sign(
        &TestKey::server_signer(),
        1_700_000_000,
        1,
        Vec::new(),
        "hi".to_owned(),
    );
    let json = event.json();
    assert_eq!(
        read(&format!(r#"["EVENT","lobby",{json}]"#)),
        Some(RelayMessage::Event {
            subscription: "lobby".to_owned(),
            event,
        })
    );
    let id = "ab".repeat(32);
    assert_eq!(
        read(&format!(r#"["OK","{id}",false,"invalid: event expired"]"#)),
        Some(RelayMessage::Ok {
            event: id.parse::<EventId>().unwrap(),
            accepted: false,
            reason: "invalid: event expired".to_owned(),
        })
    );
    assert_eq!(
        read(r#"["EOSE","lobby"]"#),
        Some(RelayMessage::Eose {
            subscription: "lobby".to_owned()
        })
    );
    assert_eq!(
        read(r#"["CLOSED","lobby","error: shutting down",1]"#),
        Some(RelayMessage::Closed {
            subscription: "lobby".to_owned(),
            reason: "error: shutting down".to_owned(),
        })
    );
    assert_eq!(
        read(r#"["NOTICE","slow down"]"#),
        Some(RelayMessage::Notice("slow down".to_owned()))
    );
    assert_eq!(read(r#"["AUTH","challenge"]"#), None);
    assert_eq!(read(r#"["COUNT","lobby",{"count":3}]"#), None);
}

#[test]
fn a_message_short_of_its_fields_or_of_no_array_does_not_read() {
    for text in [
        r#"["EOSE"]"#,
        r#"["OK","ab",true,"x"]"#,
        r#"["EVENT","lobby",{}]"#,
        r#"{"EOSE":"lobby"}"#,
        "[]",
    ] {
        assert!(Json::parse::<MaybeRelayMessage>(text).is_err(), "{text}");
    }
}
