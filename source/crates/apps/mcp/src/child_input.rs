use std::collections::VecDeque;
use std::io::Write as _;
use std::process::ChildStdin;
use std::sync::{Arc, Condvar};

use campfire_threads::{Job, Worker, WorkerLock};

/// A child's standard input, written on a thread of its own from a queue of a bounded length, so
/// a game that reads nothing delays no caller (02-engine-core.md, A game is one thread). Closed, it
/// drops what it did not write, and the child reads its end once the thread let go of the pipe.
#[derive(Debug)]
pub(crate) struct ChildInput {
    queue: Arc<InputQueue>,
    /// Left to the process's exit: a write to a child that reads nothing blocks until the child
    /// ends.
    _writer: Worker,
}

#[derive(Debug)]
struct InputQueue {
    state: WorkerLock<InputState>,
    wake: Condvar,
}

#[derive(Debug, Default)]
struct InputState {
    bytes: VecDeque<u8>,
    /// The bytes the thread took and writes.
    writing: usize,
    closed: bool,
}

/// Why the input takes no more bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InputRefusal {
    /// A stop closed it, or the child did.
    Closed,
    /// It holds as many bytes as its bound.
    Full,
}

impl ChildInput {
    /// The most bytes the thread takes for one write.
    const CHUNK: usize = 1 << 16;

    pub(crate) fn new(pipe: ChildStdin) -> Self {
        let queue = Arc::new(InputQueue {
            state: WorkerLock::new(InputState::default()),
            wake: Condvar::new(),
        });
        let writer = Worker::start_left(Job::ChildPipe, {
            let queue = Arc::clone(&queue);
            move || queue.write_to(pipe)
        });
        Self {
            queue,
            _writer: writer,
        }
    }

    /// Queues `bytes`, refused whole when the queue would pass `bound` bytes not yet written.
    pub(crate) fn push(&self, bytes: &[u8], bound: usize) -> Result<(), InputRefusal> {
        let mut state = self.queue.state.lock();
        if state.closed {
            return Err(InputRefusal::Closed);
        }
        if state.bytes.len() + state.writing + bytes.len() > bound {
            return Err(InputRefusal::Full);
        }
        state.bytes.extend(bytes);
        self.queue.wake.notify_one();
        Ok(())
    }

    /// Drops what it did not write, and closes the pipe once its thread finishes the write it
    /// holds.
    pub(crate) fn close(&self) {
        self.queue.close(&mut self.queue.state.lock());
    }
}

impl Drop for ChildInput {
    fn drop(&mut self) {
        self.queue.close(&mut self.queue.state.lock_to_close());
    }
}

impl InputQueue {
    fn close(&self, state: &mut InputState) {
        state.closed = true;
        state.bytes.clear();
        self.wake.notify_one();
    }

    /// Writes the queue's bytes to `pipe` until it closes, or a write fails, as of a child that
    /// closed its input, which closes the queue.
    fn write_to(&self, mut pipe: ChildStdin) {
        let mut chunk = Vec::with_capacity(ChildInput::CHUNK);
        loop {
            {
                let mut state = self.state.lock();
                while state.bytes.is_empty() && !state.closed {
                    state = self.state.wait(&self.wake, state);
                }
                if state.closed {
                    return;
                }
                let count = state.bytes.len().min(ChildInput::CHUNK);
                chunk.clear();
                chunk.extend(state.bytes.drain(..count));
                state.writing = count;
            }
            let written = pipe.write_all(&chunk).and_then(|()| pipe.flush());
            let mut state = self.state.lock();
            state.writing = 0;
            if written.is_err() {
                self.close(&mut state);
                return;
            }
        }
    }
}
