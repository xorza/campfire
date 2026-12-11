use std::io::{self, Write};

use campfire_common::ErrorReport;
use campfire_log::{JsonText, LogEvent, LogLine};
use campfire_store::{StreamSender, StreamWriter};
use serde::{Deserialize, Serialize};
use tracing::{error, warn};
use tracing_subscriber::fmt::MakeWriter;

/// One stream of the log while the binary runs, the terminal's or the JSON file's, which a
/// worker writes, so the thread that logs waits neither for the stream nor for room: a line that
/// comes while the worker holds `Logging`'s buffer full is dropped and counted, and `LinesLost`
/// says how many once room is back (02-engine-core.md, Every thread is a job of one list). The
/// binary holds it from `Logging::start` to the end of `main`: dropped, it writes the lines its
/// worker still holds, and logs a write that failed. A panic waits for its worker to write them
/// (`PanicLog`); a crash of another kind, as a signal's, loses the lines its worker held.
#[must_use = "dropping it ends the stream's worker, and the lines after that are lost"]
#[derive(Debug)]
pub struct LogWriter {
    stream: LogStream,
    /// None for a file the binary was not asked for, or could not create.
    writer: Option<StreamWriter>,
}

/// A stream of the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogStream {
    /// The text lines on standard error.
    Terminal,
    /// The JSON lines of the file `CAMPFIRE_LOG` names.
    File,
}

/// A layer's writer: each event's line goes into its stream's buffer.
#[derive(Debug, Clone)]
pub(crate) struct LogLines(pub(crate) StreamSender);

/// One event's line, as the layer writes it.
#[derive(Debug)]
pub(crate) struct LineWriter<'a>(&'a StreamSender);

/// The log's `stream` lost `lines` lines, which came while its worker held a full buffer, as a
/// disk or a terminal that stalls leaves it: the stream holds this line where they are missing,
/// and the other stream holds it too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct LinesLost {
    #[serde(deserialize_with = "LogLine::json")]
    pub stream: LogStream,
    pub lines: u64,
}

impl LogEvent for LinesLost {
    const MESSAGE: &'static str = "a log stream lost lines while its buffer was full";

    fn log(&self) {
        warn!(stream = %JsonText(&self.stream), lines = self.lines, "{}", Self::MESSAGE);
    }
}

impl LogWriter {
    pub(crate) const fn of(stream: LogStream, writer: Option<StreamWriter>) -> Self {
        Self { stream, writer }
    }

    /// The handle of the stream's layer, when the stream is written.
    pub(crate) fn lines(&self) -> Option<LogLines> {
        self.writer.as_ref().map(|writer| LogLines(writer.sender()))
    }
}

impl Drop for LogWriter {
    fn drop(&mut self) {
        let Some(writer) = self.writer.take() else {
            return;
        };
        if let Some(failure) = writer.close() {
            error!(stream = %JsonText(&self.stream), error = %ErrorReport::of(&failure), "a log stream stopped before it wrote all its lines");
        }
    }
}

impl<'a> MakeWriter<'a> for LogLines {
    type Writer = LineWriter<'a>;

    fn make_writer(&'a self) -> LineWriter<'a> {
        LineWriter(&self.0)
    }
}

impl Write for LineWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.put(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use campfire_log::internals::round_trip;

    use super::*;

    #[test]
    fn the_event_reads_back_what_it_logs() {
        for stream in [LogStream::Terminal, LogStream::File] {
            round_trip(&LinesLost { stream, lines: 3 });
        }
    }
}
