use std::io::{self, Write};
use std::mem;
use std::path::Path;
use std::sync::{Arc, Condvar};

use campfire_platform::UserOnly;
use campfire_threads::{ThreadName, Worker, WorkerLock};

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
/// it running. A crash loses what the buffer held.
#[derive(Debug)]
pub struct StreamWriter {
    shared: Arc<StreamShared>,
    /// Dropped after the writer's `Drop` closes it.
    _worker: Worker,
}

/// What the callers and the worker share.
#[derive(Debug)]
struct StreamShared {
    state: WorkerLock<StreamState>,
    /// The worker waits on it for bytes or for the close.
    filled: Condvar,
    /// A drain waits on it for the worker's write to end.
    written: Condvar,
    bound: usize,
}

/// All that the callers and the worker both write, under one lock.
#[derive(Debug, Default)]
struct StreamState {
    /// The bytes the callers put and the worker has not taken yet.
    bytes: Vec<u8>,
    /// The pieces dropped for want of room since the worker last took the buffer: above zero
    /// only while `bytes` holds some, so the worker that takes the one takes the other.
    lost: u64,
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
        Ok(Self::start(name.into(), file, bound, Box::new(lost)))
    }

    /// A writer that writes to `file` on the worker `name`, with a buffer of `bound` bytes.
    fn start<W: Write + Send + 'static>(
        name: ThreadName,
        file: W,
        bound: usize,
        lost: Box<dyn Fn(u64) + Send>,
    ) -> Self {
        assert!(bound > 0, "a stream's buffer holds a byte");
        let shared = Arc::new(StreamShared {
            state: WorkerLock::default(),
            filled: Condvar::new(),
            written: Condvar::new(),
            bound,
        });
        let writing = Arc::clone(&shared);
        let worker = Worker::start(name, move || writing.write(file, &lost));
        Self {
            shared,
            _worker: worker,
        }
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

    /// Closes the stream, as a drop does, once the worker wrote what the buffer held; the
    /// failure that stopped it, if one did and no `take_failure` took it.
    pub fn close(self) -> Option<StreamError> {
        let shared = Arc::clone(&self.shared);
        drop(self);
        shared.state.lock().failure.take()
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
            if let Err(error) = written {
                state.stopped = true;
                state.bytes = Vec::new();
                state.lost = 0;
                state.failure = Some(error);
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
/// worker joins it as it drops after this.
impl Drop for StreamWriter {
    fn drop(&mut self) {
        let mut state = self.shared.state.lock_to_close();
        state.closing = true;
        drop(state);
        self.shared.filled.notify_one();
    }
}

#[cfg(test)]
mod tests;
