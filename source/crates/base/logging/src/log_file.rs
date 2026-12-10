use std::io::{self, Write};

use campfire_log::LogEvent;
use campfire_store::{StreamSender, StreamWriter};
use serde::Deserialize;
use tracing::{error, warn};
use tracing_subscriber::fmt::MakeWriter;

use campfire_common::ErrorReport;

/// The JSON log file while the binary runs, which a worker writes, so the thread that logs
/// waits neither for the disk nor for room: a line that comes while the worker holds
/// `Logging`'s buffer full is dropped and counted, and `LinesLost` says how many once room is
/// back (02-engine-core.md, Every thread is a job of one list). The binary holds it from
/// `Logging::start` to the end of `main`: dropped, it writes the lines its worker still holds,
/// and logs a write that failed. A panic waits for its worker to write them (`PanicLog`); a crash
/// of another kind, as a signal's, loses the lines its worker held.
#[must_use = "dropping it ends the file's worker, and the lines after that are lost"]
#[derive(Debug, Default)]
pub struct LogFile(Option<StreamWriter>);

/// The file layer's writer: each event's line goes into the worker's buffer.
#[derive(Debug, Clone)]
pub(crate) struct LogLines(pub(crate) StreamSender);

/// One event's line, as the layer writes it.
#[derive(Debug)]
pub(crate) struct LineWriter<'a>(&'a StreamSender);

/// The log file lost `lines` lines, which came while its worker held a full buffer, as a disk
/// that stalls leaves it: the file holds this line where they are missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct LinesLost {
    pub lines: u64,
}

impl LogEvent for LinesLost {
    const MESSAGE: &'static str = "the log file lost lines while its buffer was full";

    fn log(&self) {
        warn!(lines = self.lines, "{}", Self::MESSAGE);
    }
}

impl LogFile {
    pub(crate) const fn of(writer: StreamWriter) -> Self {
        Self(Some(writer))
    }
}

impl Drop for LogFile {
    fn drop(&mut self) {
        let Some(writer) = self.0.take() else {
            return;
        };
        if let Some(failure) = writer.close() {
            error!(error = %ErrorReport::of(&failure), "the log file stopped before it wrote all its lines");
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
        round_trip(&LinesLost { lines: 3 });
    }
}
