use std::io::{BufRead, ErrorKind};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::{fmt, io, mem, str};

use bevy_ecs::resource::Resource;
use bevy_platform::cell::SyncCell;
use campfire_codec::Json;
use campfire_common::ErrorReport;
use campfire_console::{
    ConsoleAnswer, ConsoleRefusal, GameRole, Output, Reply, Request, RequestId,
};
use campfire_log::LogTap;
use campfire_store::{StreamSender, StreamWriter};
use campfire_threads::{Job, Worker};
use serde::Deserialize;
use tracing::warn;

use crate::console::console_event_ref::ConsoleEventRef;
use crate::console::log_seen::LogSeen;

/// A game's console on its standard streams (02-engine-core.md, A game's console is its standard
/// streams): its opening line first; a reader on a thread of its own queues each line of the
/// standard input, `LINES_MAX` at the most, each of `MAX_LINE_LEN` bytes at the most, so a parent
/// that writes faster than a frame reads waits on its pipe, and one that writes no newline grows
/// nothing; and the standard output a worker's stream, so no thread waits for a parent that reads
/// it slowly (02-engine-core.md, Every thread is a job of one list): each event of the log goes
/// to it as it is logged, dropped and counted while its buffer is full, and each reply is a line
/// it keeps, the console taking no request past the replies it keeps room for, so a parent that
/// reads no reply waits on its input's pipe and loses none. Its input's end stops its game as a
/// stop's signal does (02-engine-core.md, A game stops as its console's input ends).
#[derive(Resource)]
pub struct ConsoleStdio {
    /// In a cell that makes the resource `Sync`, as a receiver is not and its one reader holds it
    /// `&mut`.
    lines: SyncCell<Receiver<Vec<u8>>>,
    ended: bool,
    seen: Arc<LogSeen>,
    /// The requests taken whose replies are not put yet: with the kept lines that wait for their
    /// write, `LINES_MAX` at most, so the output refuses no reply.
    owed: usize,
    out: StreamSender,
    _reader: Worker,
}

/// A console opened on the standard streams: its streams, and the stream of its standard output,
/// which its game keeps past the console to the end of its log, writing what it holds as it
/// drops, within an exit's wait, so an event logged as the game ends, why it did not start among
/// them, reaches its parent.
#[derive(Debug)]
pub struct OpenConsole {
    pub stdio: ConsoleStdio,
    pub out: StreamWriter,
}

impl fmt::Debug for ConsoleStdio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConsoleStdio")
            .field("ended", &self.ended)
            .field("seen", &self.seen)
            .field("owed", &self.owed)
            .finish_non_exhaustive()
    }
}

/// The id of a line that reads as no request, when it holds one.
#[derive(Debug, Deserialize)]
struct UnreadId {
    id: RequestId,
}

/// What a line of the input reads as.
#[derive(Debug, PartialEq)]
enum ReadLine {
    Request(Request),
    /// A line that reads as no request but names its id, whose refusal answers it.
    Refused(Reply),
    /// A line that names no id, which is logged.
    Unread,
}

impl ConsoleStdio {
    /// The most bytes of a line, which a request, one line of a few JSON fields, comes nowhere
    /// near: a longer line is skipped.
    pub const MAX_LINE_LEN: usize = 1 << 16;

    /// The most lines queued for the frame, 4 MiB with `MAX_LINE_LEN`: a full queue blocks the
    /// reader, and so the parent's pipe. As many replies wait at most, taken or kept.
    pub const LINES_MAX: usize = 64;

    /// The bytes of events the standard output holds before it drops one, as the log's streams
    /// hold.
    const OUT_BUFFER: usize = 1 << 20;

    /// Opens the console of a game of `role` on the standard streams, its log's events taken
    /// from `tap`.
    pub fn open(role: GameRole, tap: &LogTap) -> OpenConsole {
        let writer = StreamWriter::standard_output(
            Job::ConsoleOut,
            Self::OUT_BUFFER,
            Self::LINES_MAX,
            |events| {
                warn!(
                    events,
                    "the console's standard output dropped events, as its reader fell behind"
                );
            },
        );
        let out = writer.sender();
        Self::put_kept(&out, &Output::opening(role));
        let seen = Arc::new(LogSeen::default());
        tap.start({
            let seen = Arc::clone(&seen);
            let out = out.clone();
            move |record| {
                seen.see(record);
                out.put(ConsoleEventRef::of(record).line().as_bytes());
            }
        });
        let (queue, lines) = mpsc::sync_channel(Self::LINES_MAX);
        let reader = Worker::start_left(Job::Console, move || {
            Self::read_lines(io::stdin().lock(), &queue);
        });
        let stdio = Self {
            lines: SyncCell::new(lines),
            ended: false,
            seen,
            owed: 0,
            out,
            _reader: reader,
        };
        OpenConsole { stdio, out: writer }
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
    pub const fn seen(&self) -> &Arc<LogSeen> {
        &self.seen
    }

    /// Whether the input ended, and its last line was taken.
    pub const fn is_ended(&self) -> bool {
        self.ended
    }

    /// Adds each line the reader queued that reads as a request to `requests`, in its order, as
    /// many as the output keeps room for the replies of; a line that reads as none is refused at
    /// once, when it names its id, and logged when it names none. The input's end, once its last
    /// line is read, ends the console.
    pub fn take(&mut self, requests: &mut Vec<Request>) {
        let room = (self.out.kept_room())
            .checked_sub(self.owed)
            .expect("the replies owed and kept are at most the kept lines");
        let lines = self.lines.get();
        for _ in 0..room {
            match lines.try_recv() {
                Ok(line) => match Self::read_bytes(&line) {
                    ReadLine::Request(request) => {
                        self.owed += 1;
                        requests.push(request);
                    }
                    ReadLine::Refused(reply) => Self::put_kept(&self.out, &Output::Reply(reply)),
                    ReadLine::Unread => {}
                },
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.ended = true;
                    break;
                }
            }
        }
    }

    /// Writes `reply`, of a request `take` took, to the standard output.
    pub fn send(&mut self, reply: Reply) {
        self.owed = (self.owed.checked_sub(1)).expect("a reply answers a request the console took");
        Self::put_kept(&self.out, &Output::Reply(reply));
    }

    /// Puts `output` on `out` as a kept line, whose room `take` held.
    fn put_kept(out: &StreamSender, output: &Output) {
        let mut line = Json::write(output);
        line.push('\n');
        out.put_kept(line.as_bytes())
            .expect("the console takes no request past the replies its output keeps");
    }

    /// What the bytes of `line` read as, as `read` reads its text; unread for a line that is not
    /// UTF-8, which is logged, as it names no id it can be refused by.
    fn read_bytes(line: &[u8]) -> ReadLine {
        match str::from_utf8(line) {
            Ok(line) => Self::read(line),
            Err(error) => {
                warn!(error = %ErrorReport::of(&error), "a line of the console is not UTF-8");
                ReadLine::Unread
            }
        }
    }

    /// What `line` reads as: its request; a refusal, with no tick, of a line that reads as no
    /// request but names its id; unread, logged, when it names none.
    fn read(line: &str) -> ReadLine {
        let error = match Json::parse::<Request>(line) {
            Ok(request) => return ReadLine::Request(request),
            Err(error) => error,
        };
        let report = ErrorReport::of(&error);
        if let Ok(UnreadId { id }) = Json::parse::<UnreadId>(line) {
            return ReadLine::Refused(Reply {
                id,
                tick: None,
                answer: ConsoleAnswer::Refused(ConsoleRefusal::Unread {
                    error: report.to_string(),
                }),
            });
        }
        warn!(error = %report, "a line of the console reads as no request, of no id");
        ReadLine::Unread
    }
}

#[cfg(test)]
mod tests;
