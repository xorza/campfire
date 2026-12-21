use std::collections::BTreeMap;
use std::io::BufReader;

use campfire_console::{ConsoleAsk, ConsoleEvent, EventLevel, FieldValue};
use campfire_log::{LogLevel, LogRecord, LogValue};

use super::*;

/// The line of `record` as the driver reads it.
fn event(record: &LogRecord) -> ConsoleEvent {
    let line = ConsoleEventRef::of(record).line();
    let line = line.strip_suffix('\n').unwrap();
    let Output::Event(event) = Json::parse::<Output>(line).unwrap() else {
        panic!("an event's line reads as an event");
    };
    event
}

#[test]
fn a_record_becomes_its_event_with_its_message_and_tick_apart() {
    let text = |text: &str| LogValue::Text(text.to_owned());
    let record = |level, fields| LogRecord {
        level,
        target: "campfire_runner",
        fields,
    };
    let failed = record(
        LogLevel::Warn,
        vec![
            ("message", text("a call failed")),
            ("tick", LogValue::Unsigned(7)),
            ("unit", LogValue::Unsigned(4)),
            ("hook", text("on_hit")),
            ("late", LogValue::Bool(true)),
            ("share", LogValue::Float(0.5)),
            ("behind", LogValue::Integer(-2)),
        ],
    );
    assert_eq!(
        event(&failed),
        ConsoleEvent {
            level: EventLevel::Warn,
            target: "campfire_runner".to_owned(),
            tick: Some(7),
            message: Some("a call failed".to_owned()),
            fields: BTreeMap::from([
                ("behind".to_owned(), FieldValue::Integer(-2)),
                ("hook".to_owned(), FieldValue::Text("on_hit".to_owned())),
                ("late".to_owned(), FieldValue::Bool(true)),
                ("share".to_owned(), FieldValue::Float(0.5)),
                // A number reads as the first kind that holds it, as the driver reads it.
                ("unit".to_owned(), FieldValue::Integer(4)),
            ]),
        }
    );
    // A message that is no text and a tick below 0 stay fields; of two fields of one name the
    // last stands, as a map keeps it.
    let odd = record(
        LogLevel::Info,
        vec![
            ("message", text("first")),
            ("message", LogValue::Integer(3)),
            ("tick", LogValue::Unsigned(2)),
            ("tick", LogValue::Integer(-1)),
        ],
    );
    let odd = event(&odd);
    assert_eq!((odd.message, odd.tick), (None, None));
    assert_eq!(
        odd.fields,
        BTreeMap::from([
            ("message".to_owned(), FieldValue::Integer(3)),
            ("tick".to_owned(), FieldValue::Integer(-1)),
        ])
    );
}

#[test]
fn the_reader_queues_each_line_within_the_most_and_blocks_on_a_full_queue() {
    // A line of one byte, one of 70,000, past the 65,536 a line may be, and one more: the
    // long one is skipped to its newline, whole, though it comes in several reads.
    let mut input = b"a\n".to_vec();
    input.extend(vec![b'x'; 70_000]);
    input.extend(b"\nb\r\n");
    let (queue, lines) = mpsc::sync_channel(ConsoleStdio::LINES_MAX);
    ConsoleStdio::read_lines(BufReader::with_capacity(4096, input.as_slice()), &queue);
    drop(queue);
    let read: Vec<Vec<u8>> = lines.iter().collect();
    assert_eq!(read, [b"a".to_vec(), b"b".to_vec()]);
    // A line of exactly the most is a line, and a last one with no newline too.
    let mut input = vec![b'y'; ConsoleStdio::MAX_LINE_LEN];
    input.extend(b"\nlast");
    let (queue, lines) = mpsc::sync_channel(ConsoleStdio::LINES_MAX);
    ConsoleStdio::read_lines(input.as_slice(), &queue);
    drop(queue);
    let read: Vec<usize> = lines.iter().map(|line| line.len()).collect();
    assert_eq!(read, [ConsoleStdio::MAX_LINE_LEN, 4]);

    // A queue of one line blocks the reader, which a take wakes: three lines arrive in order,
    // and the input's end shows once the last is taken. With the replies of all but two owed,
    // a take takes two lines, and the third once a reply is put.
    let (queue, lines) = mpsc::sync_channel(1);
    let reader = Worker::start(Job::Console, move || {
        ConsoleStdio::read_lines(&b"{\"id\":1,\"ask\":\"status\"}\n{\"id\":2,\"ask\":\"status\"}\n{\"id\":3,\"ask\":\"status\"}\n"[..], &queue);
    });
    let writer = StreamWriter::standard_output(Job::ConsoleOut, 1, ConsoleStdio::LINES_MAX, drop);
    let mut stdio = ConsoleStdio {
        lines: SyncCell::new(lines),
        ended: false,
        seen: Arc::default(),
        owed: ConsoleStdio::LINES_MAX - 2,
        out: writer.sender(),
        _reader: reader,
    };
    let mut requests = Vec::new();
    while requests.len() < 2 {
        stdio.take(&mut requests);
    }
    stdio.take(&mut requests);
    let ids = |requests: &[Request]| -> Vec<u64> {
        requests.iter().map(|request| request.id.0).collect()
    };
    assert_eq!(ids(&requests), [1, 2]);
    assert_eq!(stdio.owed, ConsoleStdio::LINES_MAX);
    stdio.owed -= 1;
    while requests.len() < 3 {
        stdio.take(&mut requests);
    }
    assert_eq!(ids(&requests), [1, 2, 3]);
    // With no room, the input's end waits for a reply; with room, it shows.
    stdio.take(&mut requests);
    assert!(!stdio.is_ended());
    stdio.owed = 0;
    while !stdio.is_ended() {
        stdio.take(&mut requests);
    }
    drop(writer);
}

#[test]
fn a_line_reads_as_its_request_or_as_none() {
    assert_eq!(
        ConsoleStdio::read(r#"{"id":1,"ask":"status"}"#),
        ReadLine::Request(Request {
            id: RequestId(1),
            ask: ConsoleAsk::Status,
        })
    );
    let ReadLine::Refused(refused) = ConsoleStdio::read(r#"{"id":3,"ask":"what"}"#) else {
        panic!("a line of an id that reads as no request is refused");
    };
    assert_eq!((refused.id, refused.tick), (RequestId(3), None));
    assert!(matches!(
        refused.answer,
        ConsoleAnswer::Refused(ConsoleRefusal::Unread { .. })
    ));
    assert_eq!(ConsoleStdio::read("no request"), ReadLine::Unread);
    // A line of bytes that are not UTF-8 reads as none, and one that are reads as its text.
    assert_eq!(
        ConsoleStdio::read_bytes(&[b'{', 0xff, b'}']),
        ReadLine::Unread
    );
    assert_eq!(
        ConsoleStdio::read_bytes(br#"{"id":1,"ask":"status"}"#),
        ConsoleStdio::read(r#"{"id":1,"ask":"status"}"#)
    );
}
