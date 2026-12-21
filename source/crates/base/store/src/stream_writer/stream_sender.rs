use std::sync::Arc;
use std::time::Duration;

use crate::stream_writer::StreamShared;
use crate::stream_writer::error::KeptFull;

/// Puts pieces into a `StreamWriter`'s buffer, and never waits to; see `StreamWriter`.
#[derive(Debug, Clone)]
pub struct StreamSender(pub(super) Arc<StreamShared>);

impl StreamSender {
    /// Puts `piece` at the end of the buffer, for the worker; counts it lost while the buffer is
    /// full, and does nothing once the worker stopped at a failure, or the writer dropped. It
    /// takes bytes and no closure, so no code of a caller runs under the buffer's lock, and none
    /// can leave it poisoned for the next caller.
    pub fn put(&self, piece: &[u8]) {
        let shared = &self.0;
        let mut state = shared.state.lock();
        if state.closing || state.stopped {
            return;
        }
        if state.bytes.len() >= shared.bounds.buffer {
            state.lost += 1;
            return;
        }
        state.bytes.extend_from_slice(piece);
        drop(state);
        shared.filled.notify_one();
    }

    /// Puts `line` at the end of the buffer, kept however full the buffer is, as a line its
    /// reader waits for; `KeptFull` when the writer's `kept_most` kept lines wait for their
    /// write's end. Like `put`, it does nothing once the worker stopped, or the writer dropped.
    pub fn put_kept(&self, line: &[u8]) -> Result<(), KeptFull> {
        let shared = &self.0;
        let mut state = shared.state.lock();
        if state.closing || state.stopped {
            return Ok(());
        }
        let most = shared.bounds.kept_most;
        if state.kept + state.kept_writing == most {
            return Err(KeptFull { most });
        }
        state.bytes.extend_from_slice(line);
        state.kept += 1;
        drop(state);
        shared.filled.notify_one();
        Ok(())
    }

    /// The kept lines `put_kept` takes before it refuses one, as the waiting ones' writes end.
    pub fn kept_room(&self) -> usize {
        let shared = &self.0;
        let state = shared.state.lock();
        shared.bounds.kept_most - state.kept - state.kept_writing
    }

    /// Waits until the worker wrote all that was put, for `bound` at most; whether it did, which
    /// a stream stopped at a failure never does.
    pub fn drain(&self, bound: Duration) -> bool {
        let shared = &self.0;
        let mut whole = false;
        shared.state.wait_for(&shared.written, bound, |state| {
            whole = !state.stopped && state.bytes.is_empty() && !state.writing;
            whole || state.stopped
        });
        whole
    }
}
