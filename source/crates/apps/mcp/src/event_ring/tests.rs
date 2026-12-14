use std::collections::BTreeMap;

use campfire_console::FieldValue;

use super::*;

fn event(level: EventLevel, target: &str, tick: Option<u64>, message: &str) -> ConsoleEvent {
    ConsoleEvent {
        level,
        target: target.to_owned(),
        tick,
        message: Some(message.to_owned()),
        fields: BTreeMap::new(),
    }
}

fn messages(events: &[ConsoleEvent]) -> Vec<&str> {
    (events.iter())
        .map(|event| event.message.as_deref().unwrap())
        .collect()
}

#[test]
fn the_ring_drops_its_oldest_event_past_its_most() {
    let mut ring = EventRing::default();
    for number in 0..=EventRing::EVENTS {
        let number = u64::try_from(number).unwrap();
        ring.push(event(EventLevel::Info, "a", Some(number), "one"));
    }
    let all = EventFilter {
        level: EventLevel::Trace,
        target: None,
        since_tick: None,
        limit: usize::MAX,
    };
    let kept = ring.latest(&all);
    assert_eq!(kept.len(), EventRing::EVENTS);
    assert_eq!(kept[0].tick, Some(1));
    assert_eq!(
        kept[EventRing::EVENTS - 1].tick,
        Some(u64::try_from(EventRing::EVENTS).unwrap())
    );
}

#[test]
fn a_read_takes_the_latest_events_its_filter_passes() {
    let mut ring = EventRing::default();
    let table = [
        (EventLevel::Warn, "a::b", Some(5), "first"),
        (EventLevel::Error, "a", Some(4), "too early"),
        (EventLevel::Info, "a", Some(6), "too low"),
        (EventLevel::Error, "b::a", Some(6), "another target"),
        (EventLevel::Warn, "a", None, "of no tick"),
        (EventLevel::Warn, "a", Some(5), "second"),
        (EventLevel::Error, "ab", Some(9), "third"),
        (EventLevel::Debug, "a", Some(9), "last, too low"),
    ];
    for (level, target, tick, message) in table {
        let mut event = event(level, target, tick, message);
        // An error's fields, the cause of a failure among them, which its text says.
        if message == "third" {
            let cause = FieldValue::Text("no such mode".to_owned());
            event.fields.insert("error".to_owned(), cause);
        }
        ring.push(event);
    }
    let filter = |limit| EventFilter {
        level: EventLevel::Warn,
        target: Some("a".to_owned()),
        since_tick: Some(5),
        limit,
    };
    assert_eq!(messages(&ring.latest(&filter(2))), ["second", "third"]);
    assert_eq!(
        messages(&ring.latest(&filter(9))),
        ["first", "second", "third"]
    );
    assert!(ring.latest(&filter(0)).is_empty());
    // Each part of the filter matters: with none, every event passes.
    let all = EventFilter {
        level: EventLevel::Trace,
        target: None,
        since_tick: None,
        limit: 9,
    };
    assert_eq!(ring.latest(&all).len(), 8);
    // Its last errors are its errors alone, the oldest first.
    assert_eq!(
        ring.last_errors(),
        "a: too early\nb::a: another target\nab: third error=no such mode"
    );
    assert_eq!(EventRing::default().last_errors(), "");
}
