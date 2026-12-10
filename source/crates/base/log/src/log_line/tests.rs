use std::net::Ipv4Addr;

use serde::Serialize;
use tracing::{info, info_span};

use super::*;
use crate::json_layer::internals::{capture, round_trip};
use crate::json_text::JsonText;

#[derive(Debug, PartialEq, Eq, Deserialize)]
struct Opened {
    port: u16,
    #[serde(deserialize_with = "LogLine::text")]
    address: Ipv4Addr,
    #[serde(deserialize_with = "LogLine::json")]
    route: Route,
}

/// A value with no text form of its own, which an event logs as its JSON.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Route {
    Direct,
    Via { hops: u8 },
}

impl LogEvent for Opened {
    const MESSAGE: &'static str = "opened";

    fn log(&self) {
        info!(
            port = self.port,
            address = %self.address,
            route = %JsonText(&self.route),
            "{}",
            Self::MESSAGE
        );
    }
}

#[test]
fn a_line_reads_as_the_event_of_its_message_only() {
    round_trip(&Opened {
        port: 4433,
        address: Ipv4Addr::new(192, 168, 0, 4),
        route: Route::Via { hops: 2 },
    });
    let line = |fields: &str| {
        LogLine::parse(&format!(
            r#"{{"level":"INFO","target":"t","fields":{fields}}}"#
        ))
        .unwrap()
    };
    let other = line(r#"{"message":"closed","port":1}"#);
    assert_eq!((other.level, other.target.as_str()), (LogLevel::Info, "t"));
    // A line of another message is no error and no event.
    assert_eq!(other.read::<Opened>().unwrap(), None);
    // The message names the event, and its fields do not read: an address with a fifth part.
    let flawed = line(r#"{"message":"opened","port":1,"address":"1.2.3.4.5"}"#);
    assert!(flawed.read::<Opened>().is_err());
    assert!(LogLine::parse("{").is_err());
    // A line names the spans it was logged in, root first: a field of each reads by its span.
    let lines = capture(|| {
        let _session = info_span!("session", id = "s1").entered();
        let _tick = info_span!("tick", n = 7).entered();
        info!("ran");
    });
    let ran = LogLine::parse(&lines[0]).unwrap();
    // Each span once: the list holds the event's own last, so the line names it under no key
    // of its own.
    let names: Vec<_> = ran.spans.iter().map(|span| span.text("name")).collect();
    assert_eq!(names, [Some("session"), Some("tick")]);
    assert!(!lines[0].contains(r#""span":"#), "{}", lines[0]);
    assert_eq!(ran.span_text("session", "id"), Some("s1"));
    assert_eq!(ran.span_text("tick", "id"), None);
    assert_eq!(ran.span_text("frame", "id"), None);
    assert_eq!(other.span_text("session", "id"), None);
    assert!(LogLevel::Warn > LogLevel::Info && LogLevel::Error > LogLevel::Warn);
}
