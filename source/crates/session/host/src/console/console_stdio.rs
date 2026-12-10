use std::collections::BTreeMap;
use std::io::{self, BufRead, ErrorKind, Write};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::{mem, str};

use bevy_ecs::resource::Resource;
use campfire_codec::Json;
use campfire_common::ErrorReport;
use campfire_console::{
    ConsoleAnswer, ConsoleEvent, ConsoleRefusal, EventLevel, FieldValue, GameRole, Output, Reply,
    Request, RequestId,
};
use campfire_log::{LogLevel, LogRecord, LogValue};
use campfire_logging::LogTap;
use campfire_threads::{Job, Worker};
use serde::Deserialize;
use tracing::warn;

use crate::console::log_seen::LogSeen;

/// A game's console on its standard streams (02-engine-core.md, A game's console is its standard
/// streams): its opening line first; a reader on a thread of its own queues each line of the
/// standard input, `LINES_MAX` at the most, each of `MAX_LINE_LEN` bytes at the most, so a parent
/// that writes faster than a frame reads waits on its pipe, and one that writes no newline grows
/// nothing; and each event of the log goes to the standard output as it is logged, beside the
/// replies. Its input's end stops its game as a stop's signal does (02-engine-core.md, A game
/// stops as its console's input ends).
#[derive(Resource, Debug)]
pub struct ConsoleStdio {
    /// Behind a lock no code takes, as a receiver is no `Sync`: its one reader holds it `&mut`.
    lines: Mutex<Receiver<Vec<u8>>>,
    ended: bool,
    seen: Arc<Mutex<LogSeen>>,
    _reader: Worker,
}

/// The id of a line that reads as no request, when it holds one.
#[derive(Debug, Deserialize)]
struct UnreadId {
    id: RequestId,
}

/// Why a lock of what the log's tap saw fails: a panic as it was held.
pub(crate) const SEEN_POISONED: &str = "no code panics holding what the log's tap saw";

impl ConsoleStdio {
    /// The most bytes of a line, which a request, one line of a few JSON fields, comes nowhere
    /// near: a longer line is skipped.
    pub const MAX_LINE_LEN: usize = 1 << 16;

    /// The most lines queued for the frame, 4 MiB with `MAX_LINE_LEN`: a full queue blocks the
    /// reader, and so the parent's pipe.
    pub const LINES_MAX: usize = 64;

    /// Opens the console of a game of `role` on the standard streams, its log's events taken
    /// from `tap`.
    pub fn open(role: GameRole, tap: &LogTap) -> Self {
        Self::write(&Output::opening(role));
        let seen = Arc::new(Mutex::new(LogSeen::default()));
        tap.start({
            let seen = Arc::clone(&seen);
            move |record| {
                seen.lock().expect(SEEN_POISONED).see(record);
                Self::write(&Output::Event(Self::event(record)));
            }
        });
        let (queue, lines) = mpsc::sync_channel(Self::LINES_MAX);
        let reader = Worker::start_left(Job::Console, move || {
            Self::read_lines(io::stdin().lock(), &queue);
        });
        Self {
            lines: Mutex::new(lines),
            ended: false,
            seen,
            _reader: reader,
        }
    }

    /// Queues each line of `input`, without its end, until the input ends, its read fails or no
    /// one takes the lines: the reader thread's whole loop. Lines are read as bytes, so one that
    /// is not UTF-8 is refused as its line; a line past `MAX_LINE_LEN` is skipped to its newline
    /// and logged, so no line grows the game; a full queue blocks until the frame takes a line.
    fn read_lines(mut input: impl BufRead, queue: &SyncSender<Vec<u8>>) {
        let mut line = Vec::new();
        let mut skipping = false;
        loop {
            let read = match input.fill_buf() {
                Ok(read) => read,
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                Err(error) => {
                    warn!(error = %ErrorReport::of(&error), "the console's input does not read");
                    return;
                }
            };
            // The input's end: a last line with no newline is a line too.
            if read.is_empty() {
                if !skipping && !line.is_empty() {
                    queue.send(line).ok();
                }
                return;
            }
            let end = read.iter().position(|&byte| byte == b'\n');
            let part = &read[..end.unwrap_or(read.len())];
            if !skipping && line.len() + part.len() > Self::MAX_LINE_LEN {
                warn!(
                    most = Self::MAX_LINE_LEN,
                    "a line of the console is longer than a request may be"
                );
                line.clear();
                skipping = true;
            }
            if !skipping {
                line.extend_from_slice(part);
            }
            let used = part.len() + usize::from(end.is_some());
            input.consume(used);
            if end.is_none() {
                continue;
            }
            if mem::take(&mut skipping) {
                continue;
            }
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            if queue.send(mem::take(&mut line)).is_err() {
                return;
            }
        }
    }

    /// What the log's tap saw, which a match's console reads.
    pub const fn seen(&self) -> &Arc<Mutex<LogSeen>> {
        &self.seen
    }

    /// Whether the input ended, and its last line was taken.
    pub const fn is_ended(&self) -> bool {
        self.ended
    }

    /// Adds each line the reader queued that reads as a request to `requests`, in its order; a
    /// line that reads as none is refused at once, when it names its id, and logged when it names
    /// none. The input's end, once its last line is read, ends the console.
    pub fn take(&mut self, requests: &mut Vec<Request>) {
        let lines = self
            .lines
            .get_mut()
            .expect("no code panics holding the console's lines");
        loop {
            match lines.try_recv() {
                Ok(line) => {
                    if let Some(request) = Self::read_bytes(&line) {
                        requests.push(request);
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.ended = true;
                    break;
                }
            }
        }
    }

    /// Writes `reply` to the standard output.
    pub fn send(&self, reply: Reply) {
        Self::write(&Output::Reply(reply));
    }

    /// The request the bytes of `line` hold, as `read` reads its text; none for a line that is
    /// not UTF-8, which is logged, as it names no id it can be refused by.
    fn read_bytes(line: &[u8]) -> Option<Request> {
        match str::from_utf8(line) {
            Ok(line) => Self::read(line),
            Err(error) => {
                warn!(error = %ErrorReport::of(&error), "a line of the console is not UTF-8");
                None
            }
        }
    }

    /// The request `line` holds; none for a line that reads as no request, which is refused,
    /// with no tick, when it names its id, and logged when it names none.
    fn read(line: &str) -> Option<Request> {
        let error = match Json::parse::<Request>(line) {
            Ok(request) => return Some(request),
            Err(error) => error,
        };
        let report = ErrorReport::of(&error);
        if let Ok(UnreadId { id }) = Json::parse::<UnreadId>(line) {
            Self::write(&Output::Reply(Reply {
                id,
                tick: None,
                answer: ConsoleAnswer::Refused(ConsoleRefusal::Unread {
                    error: report.to_string(),
                }),
            }));
        } else {
            warn!(error = %report, "a line of the console reads as no request, of no id");
        }
        None
    }

    /// The console's event of `record`: its message and its tick apart from its other fields,
    /// each a message of text and a tick of no sign.
    fn event(record: &LogRecord) -> ConsoleEvent {
        let mut fields: BTreeMap<String, FieldValue> = record
            .fields
            .iter()
            .map(|(name, value)| {
                let value = match value {
                    &LogValue::Bool(value) => FieldValue::Bool(value),
                    &LogValue::Integer(value) => FieldValue::Integer(value),
                    &LogValue::Unsigned(value) => FieldValue::Unsigned(value),
                    &LogValue::Float(value) => FieldValue::Float(value),
                    LogValue::Text(text) => FieldValue::Text(text.clone()),
                };
                ((*name).to_owned(), value)
            })
            .collect();
        let message = match fields.remove("message") {
            Some(FieldValue::Text(message)) => Some(message),
            Some(other) => {
                fields.insert("message".to_owned(), other);
                None
            }
            None => None,
        };
        let tick = match fields.get("tick") {
            Some(&FieldValue::Unsigned(tick)) => Some(tick),
            Some(&FieldValue::Integer(tick)) => u64::try_from(tick).ok(),
            _ => None,
        };
        if tick.is_some() {
            fields.remove("tick");
        }
        ConsoleEvent {
            level: match record.level {
                LogLevel::Trace => EventLevel::Trace,
                LogLevel::Debug => EventLevel::Debug,
                LogLevel::Info => EventLevel::Info,
                LogLevel::Warn => EventLevel::Warn,
                LogLevel::Error => EventLevel::Error,
            },
            target: record.target.to_owned(),
            tick,
            message,
            fields,
        }
    }

    /// Writes `output` to the standard output, a line, whole, beside the lines other threads
    /// write; a write the parent no longer reads changes nothing, as its input ends with it.
    fn write(output: &Output) {
        let mut line = Json::write(output);
        line.push('\n');
        let mut out = io::stdout().lock();
        out.write_all(line.as_bytes())
            .and_then(|()| out.flush())
            .ok();
    }
}

#[cfg(test)]
mod tests {
    use std::io::BufReader;

    use campfire_console::ConsoleAsk;

    use super::*;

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
            ConsoleStdio::event(&failed),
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
                    ("unit".to_owned(), FieldValue::Unsigned(4)),
                ]),
            }
        );
        // A message that is no text and a tick below 0 stay fields.
        let odd = record(
            LogLevel::Info,
            vec![
                ("message", LogValue::Integer(3)),
                ("tick", LogValue::Integer(-1)),
            ],
        );
        let odd = ConsoleStdio::event(&odd);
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

        // A queue of one line blocks the reader, which a take wakes: three lines arrive in
        // order, and the input's end shows once the last is taken.
        let (queue, lines) = mpsc::sync_channel(1);
        let reader = Worker::start(Job::Console, move || {
            ConsoleStdio::read_lines(&b"{\"id\":1,\"ask\":\"status\"}\n{\"id\":2,\"ask\":\"status\"}\n{\"id\":3,\"ask\":\"status\"}\n"[..], &queue);
        });
        let mut stdio = ConsoleStdio {
            lines: Mutex::new(lines),
            ended: false,
            seen: Arc::default(),
            _reader: reader,
        };
        let mut requests = Vec::new();
        while !stdio.is_ended() {
            stdio.take(&mut requests);
        }
        let ids: Vec<u64> = requests.iter().map(|request| request.id.0).collect();
        assert_eq!(ids, [1, 2, 3]);
    }

    #[test]
    fn a_line_reads_as_its_request_or_as_none() {
        assert_eq!(
            ConsoleStdio::read(r#"{"id":1,"ask":"status"}"#),
            Some(Request {
                id: RequestId(1),
                ask: ConsoleAsk::Status,
            })
        );
        assert_eq!(ConsoleStdio::read(r#"{"id":3,"ask":"what"}"#), None);
        assert_eq!(ConsoleStdio::read("no request"), None);
        // A line of bytes that are not UTF-8 reads as none, and one that are reads as its text.
        assert_eq!(ConsoleStdio::read_bytes(&[b'{', 0xff, b'}']), None);
        assert_eq!(
            ConsoleStdio::read_bytes(br#"{"id":1,"ask":"status"}"#),
            ConsoleStdio::read(r#"{"id":1,"ask":"status"}"#)
        );
    }
}
