use std::io::{self, Write};
use std::mem;
use std::path::Path;
use std::sync::{Arc, Condvar};
use std::time::Duration;

use campfire_platform::UserOnly;
use campfire_threads::{ThreadName, Worker, WorkerLock};

use crate::exit_wait::EXIT_WAIT;
use crate::path_error::PathError;
use crate::stream_writer::error::StreamError;
use crate::stream_writer::stream_sender::StreamSender;

pub(crate) mod error;
pub(crate) mod stream_sender;

/// A file that a worker writes a stream of bytes to, in the order they come, with no sync, as a
/// log file needs: the caller puts each piece into a buffer, and the worker swaps it for its own
/// and writes it, so a caller waits neither for the disk nor for room. A piece put while the
/// buffer holds `bound` bytes or more is dropped and counted, so the buffer holds less than
/// `bound` bytes and one piece, and a disk that stops costs the stream its pieces and no caller
/// its time; the worker gives the count to the writer's `lost` as it next takes the buffer, when
/// room is back (02-engine-core.md, Every thread is a job of one list). A failed write or flush
/// is not retried: the worker stops, keeps the failure for the holder to take once, and the
/// pieces after it are dropped. Dropping the writer writes what the buffer holds, then ends the
/// worker; a piece put after the drop began is dropped, so callers that go on putting never keep
/// it running. The drop waits `EXIT_WAIT` for the worker, then stops the stream and leaves the
/// worker inside its write, so a disk that never answers does not hold its holder's exit
/// (02-engine-core.md, An exit waits two seconds for a disk). A crash loses what the buffer held.
/// A stream may keep lines no full buffer drops, `kept_most` of them at most between their put
/// and the end of their write, in their order among the pieces, for what its reader waits for.
#[derive(Debug)]
pub struct StreamWriter {
    shared: Arc<StreamShared>,
    /// Dropped after the writer's `Drop` closes it, or leaves it.
    worker: Worker,
}

/// What the callers and the worker share.
#[derive(Debug)]
struct StreamShared {
    state: WorkerLock<StreamState>,
    /// The worker waits on it for bytes or for the close.
    filled: Condvar,
    /// A drain and the close wait on it for the worker's write to end.
    written: Condvar,
    bounds: StreamBounds,
}

/// The bounds a writer keeps.
#[derive(Debug, Clone, Copy)]
struct StreamBounds {
    /// The bytes the buffer holds before a piece that comes is dropped.
    buffer: usize,
    /// The kept lines that wait for their write's end at most.
    kept_most: usize,
    /// The longest its close waits for the worker.
    close_wait: Duration,
}

/// All that the callers and the worker both write, under one lock.
#[derive(Debug, Default)]
struct StreamState {
    /// The bytes the callers put and the worker has not taken yet.
    bytes: Vec<u8>,
    /// The pieces dropped for want of room since the worker last took the buffer: above zero
    /// only while `bytes` holds some, so the worker that takes the one takes the other.
    lost: u64,
    /// The kept lines `bytes` holds.
    kept: usize,
    /// The kept lines of the write under way.
    kept_writing: usize,
    /// The worker writes what it took.
    writing: bool,
    failure: Option<StreamError>,
    /// The writer dropped: the worker writes what the buffer holds, and no piece is put any more.
    closing: bool,
    /// The worker stopped at a failure, so no piece is kept any more.
    stopped: bool,
}

impl StreamWriter {
    /// A file at `path` emptied, or a new one, its user's only, as every file `store` makes; one
    /// it empties keeps the access it had. Written on the worker `name`, with a buffer of `bound`
    /// bytes; the worker calls `lost` with the count of the pieces dropped while the buffer was
    /// full, holding no lock, so `lost` may put a piece that says so.
    pub fn create(
        name: impl Into<ThreadName>,
        path: &Path,
        bound: usize,
        lost: impl Fn(u64) + Send + 'static,
    ) -> Result<Self, PathError<io::Error>> {
        let open = || {
            let file = UserOnly::open_or_create(path)?;
            file.set_len(0)?;
            Ok(file)
        };
        let file = open().map_err(PathError::at(path))?;
        let bounds = StreamBounds::of(bound, 0);
        Ok(Self::start(name.into(), file, bounds, Box::new(lost)))
    }

    /// A writer to the process's standard error, as `create`'s to a file, for a terminal's log,
    /// which a write that blocks, as a full pipe's, then holds on the worker alone.
    pub fn standard_error(
        name: impl Into<ThreadName>,
        bound: usize,
        lost: impl Fn(u64) + Send + 'static,
    ) -> Self {
        let bounds = StreamBounds::of(bound, 0);
        Self::start(name.into(), io::stderr(), bounds, Box::new(lost))
    }

    /// A writer to the process's standard output, as `standard_error`'s, that also keeps
    /// `kept_most` lines, for a console whose replies its parent waits for.
    pub fn standard_output(
        name: impl Into<ThreadName>,
        bound: usize,
        kept_most: usize,
        lost: impl Fn(u64) + Send + 'static,
    ) -> Self {
        let bounds = StreamBounds::of(bound, kept_most);
        Self::start(name.into(), io::stdout(), bounds, Box::new(lost))
    }

    /// A writer that writes to `file` on the worker `name`, and keeps `bounds`.
    fn start<W: Write + Send + 'static>(
        name: ThreadName,
        file: W,
        bounds: StreamBounds,
        lost: Box<dyn Fn(u64) + Send>,
    ) -> Self {
        assert!(bounds.buffer > 0, "a stream's buffer holds a byte");
        let shared = Arc::new(StreamShared {
            state: WorkerLock::default(),
            filled: Condvar::new(),
            written: Condvar::new(),
            bounds,
        });
        let writing = Arc::clone(&shared);
        let worker = Worker::start(name, move || writing.write(file, &lost));
        Self { shared, worker }
    }

    /// A handle that puts pieces into the writer's buffer, for a caller that cannot hold the
    /// writer, as a log layer does: once the writer drops, its pieces are dropped.
    pub fn sender(&self) -> StreamSender {
        StreamSender(Arc::clone(&self.shared))
    }

    /// The write or flush that stopped the worker, the first time it is asked after the
    /// failure; none before it, and after.
    pub fn take_failure(&self) -> Option<StreamError> {
        self.shared.state.lock().failure.take()
    }

    /// Closes the stream, as a drop does, once the worker wrote what the buffer held or the
    /// close's wait passed; the failure that stopped it, if one did and no `take_failure` took
    /// it.
    pub fn close(self) -> Option<StreamError> {
        let shared = Arc::clone(&self.shared);
        drop(self);
        shared.state.lock().failure.take()
    }
}

impl StreamBounds {
    /// A buffer of `bound` bytes and `kept_most` kept lines, closed within the exit's wait.
    const fn of(bound: usize, kept_most: usize) -> Self {
        Self {
            buffer: bound,
            kept_most,
            close_wait: EXIT_WAIT,
        }
    }
}

impl StreamState {
    /// Stops the stream at `failure`: what the buffer holds is dropped, and nothing is counted or
    /// kept any more.
    fn stop(&mut self, failure: StreamError) {
        self.stopped = true;
        self.bytes = Vec::new();
        self.lost = 0;
        self.kept = 0;
        self.kept_writing = 0;
        self.failure = Some(failure);
    }
}

impl StreamShared {
    /// The worker: takes what the callers put and writes it, until the writer closes and the
    /// buffer is empty, or a write fails.
    fn write<W: Write>(&self, mut file: W, lost: &dyn Fn(u64)) {
        let mut taken = Vec::new();
        loop {
            let mut state = self.state.lock();
            while state.bytes.is_empty() && !state.closing {
                state = self.state.wait(&self.filled, state);
            }
            if state.bytes.is_empty() {
                return;
            }
            taken.clear();
            mem::swap(&mut taken, &mut state.bytes);
            let pieces = mem::take(&mut state.lost);
            state.kept_writing = mem::take(&mut state.kept);
            state.writing = true;
            drop(state);
            // Told before the write, while the buffer it emptied has room for what `lost` puts,
            // which then stands in the file where the pieces are missing.
            if pieces > 0 {
                lost(pieces);
            }
            let written = file
                .write_all(&taken)
                .map_err(StreamError::Write)
                .and_then(|()| file.flush().map_err(StreamError::Flush));
            let mut state = self.state.lock();
            state.writing = false;
            state.kept_writing = 0;
            if let Err(error) = written {
                state.stop(error);
                self.written.notify_all();
                // Stopped, it waits for its writer to close, so its worker ends only then, as
                // `Worker::check` holds every worker to.
                while !state.closing {
                    state = self.state.wait(&self.filled, state);
                }
                return;
            }
            drop(state);
            self.written.notify_all();
        }
    }
}

/// Closes the stream: the worker writes what the buffer holds, then ends, and the writer's
/// worker joins it as it drops after this. A worker that has not written it all once the
/// close's wait passed is left: the stream stops at `Unwritten`, and what the buffer held is
/// dropped.
impl Drop for StreamWriter {
    fn drop(&mut self) {
        let shared = &self.shared;
        let mut state = shared.state.lock_to_close();
        state.closing = true;
        drop(state);
        shared.filled.notify_one();
        if !self.worker.joins() {
            return;
        }
        let waited = shared.bounds.close_wait;
        let written = |state: &StreamState| !state.writing && state.bytes.is_empty();
        let mut state = shared.state.wait_to_close(&shared.written, waited, written);
        if written(&state) {
            return;
        }
        state.stop(StreamError::Unwritten { waited });
        drop(state);
        self.worker.leave();
    }
}

#[cfg(test)]
mod tests;
