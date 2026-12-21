use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver};

use campfire_threads::internals::Spin;

use super::*;
use crate::stream_writer::error::KeptFull;
use crate::test_dir::TestDir;

/// How long a test waits for a stream's worker before it fails.
const SETTLE: Duration = Duration::from_secs(10);

/// A file that holds what is written to it, each write after the test's word, and fails each
/// write of a piece that starts with `!`.
#[derive(Debug)]
struct Gated {
    gate: Receiver<()>,
    written: Arc<Mutex<Vec<u8>>>,
}

impl Write for Gated {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.gate.recv().unwrap();
        if bytes.first() == Some(&b'!') {
            return Err(io::Error::other("refused"));
        }
        self.written.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A writer over a gated file, with the word to each write, what the file holds, and each count
/// of lost pieces the worker gave.
#[derive(Debug)]
struct GatedStream {
    writer: StreamWriter,
    go: mpsc::Sender<()>,
    written: Arc<Mutex<Vec<u8>>>,
    lost: Arc<Mutex<Vec<u64>>>,
}

/// The bounds of a stream with a buffer of `buffer` bytes, whose close waits as long as a test
/// does, so no close of a test that lets its writes end leaves one.
const fn bounds(buffer: usize) -> StreamBounds {
    StreamBounds {
        buffer,
        kept_most: 2,
        close_wait: SETTLE,
    }
}

impl GatedStream {
    /// A stream with a buffer of `buffer` bytes.
    fn start(buffer: usize) -> Self {
        Self::start_bounded(bounds(buffer))
    }

    fn start_bounded(bounds: StreamBounds) -> Self {
        let (go, gate) = mpsc::channel();
        let written = Arc::new(Mutex::new(Vec::new()));
        let lost = Arc::new(Mutex::new(Vec::new()));
        let file = Gated {
            gate,
            written: Arc::clone(&written),
        };
        let counts = Arc::clone(&lost);
        let writer = StreamWriter::start(
            ThreadName::fixture("stream"),
            file,
            bounds,
            Box::new(move |pieces| counts.lock().unwrap().push(pieces)),
        );
        Self {
            writer,
            go,
            written,
            lost,
        }
    }
}

#[test]
fn pieces_go_out_in_order_and_a_full_buffer_drops_and_counts_what_follows() {
    // A buffer of 8 bytes. "ab" is taken at once and its write waits for its word; "cdef" and
    // "ghijk" then fill the buffer, so the three pieces after them are dropped, each put
    // returning at once on the test's thread, which a put that waited for room would hang.
    let GatedStream {
        writer,
        go,
        written,
        lost,
    } = GatedStream::start(8);
    let sender = writer.sender();
    let shared = Arc::clone(&writer.shared);
    sender.put(b"ab");
    Spin::until("the worker takes the first piece", || {
        shared.state.lock().writing
    });
    // Not all that was put is written: a drain that waits no time says so.
    assert!(!sender.drain(Duration::ZERO));
    sender.put(b"cdef");
    // Below the bound, a piece goes in whole, so the buffer holds 9 bytes.
    sender.put(b"ghijk");
    for piece in [&b"l"[..], b"mn", b""] {
        sender.put(piece);
    }
    // Kept lines go in however full the buffer is, in their order among the pieces, two at most
    // until their write ends: a third is refused.
    assert_eq!(sender.kept_room(), 2);
    sender.put_kept(b"K1").unwrap();
    sender.put_kept(b"K2").unwrap();
    assert_eq!(sender.put_kept(b"K3"), Err(KeptFull { most: 2 }));
    assert_eq!(sender.kept_room(), 0);
    {
        let state = shared.state.lock();
        assert_eq!(state.bytes, b"cdefghijkK1K2");
        assert_eq!(state.lost, 3);
    }
    assert!(lost.lock().unwrap().is_empty());
    // "ab" is written; the worker takes "cdefghijk" with the count, and gives the count once,
    // before the write that waits for its word.
    go.send(()).unwrap();
    Spin::until("the worker gives the count of the lost pieces", || {
        !lost.lock().unwrap().is_empty()
    });
    assert_eq!(*lost.lock().unwrap(), [3]);
    // Room is back: a piece is kept again; the kept lines taken wait for their write's end.
    sender.put(b"no");
    assert_eq!(shared.state.lock().bytes, b"no");
    assert_eq!(sender.kept_room(), 0);
    // The writer closes while the write of "cdefghijk" waits for its word: a piece put then is
    // dropped at once and not counted, so a caller that goes on putting cannot keep the worker
    // running.
    let (closed, close) = mpsc::channel();
    let closing = Worker::start(ThreadName::fixture("closing"), move || {
        closed.send(writer.close()).unwrap();
    });
    Spin::until("the writer closes", || shared.state.lock().closing);
    sender.put(b"zz");
    assert_eq!(shared.state.lock().bytes, b"no");
    // The worker writes "cdefghijk" and "no", what the buffer held, then ends, with no failure.
    go.send(()).unwrap();
    go.send(()).unwrap();
    assert!(close.recv().unwrap().is_none());
    drop(closing);
    assert_eq!(*written.lock().unwrap(), b"abcdefghijkK1K2no");
    assert_eq!(*lost.lock().unwrap(), [3]);
    assert!(sender.drain(Duration::ZERO));
    assert_eq!(sender.kept_room(), 2);
}

#[test]
fn a_failed_write_stops_the_stream_keeps_its_failure_and_drops_what_follows() {
    let GatedStream {
        writer,
        go,
        written,
        lost,
    } = GatedStream::start(4);
    let sender = writer.sender();
    sender.put(b"!x");
    go.send(()).unwrap();
    // A drain of a stream that stops ends at the stop, and says not all was written.
    assert!(!sender.drain(SETTLE));
    assert!(writer.shared.state.lock().stopped);
    // Pieces after the failure are dropped, even past the bound, and none is counted, as the
    // failure says what was lost; its worker runs on until the close, as a worker ends only so.
    for _ in 0..3 {
        sender.put(b"yyyy");
        sender.put_kept(b"kept").unwrap();
    }
    assert!(writer.shared.state.lock().bytes.is_empty());
    assert_eq!(sender.kept_room(), 2);
    assert_eq!(writer.shared.state.lock().lost, 0);
    let mut writer = writer;
    writer.worker.check();
    // Closed, the writer gives the failure that stopped it.
    let Some(StreamError::Write(failure)) = writer.close() else {
        panic!("the write failed");
    };
    assert_eq!(failure.to_string(), "refused");
    assert!(written.lock().unwrap().is_empty());
    assert!(lost.lock().unwrap().is_empty());
    // A sender that outlives its writer puts nothing.
    sender.put(b"zzzzzz");
    assert!(!sender.drain(Duration::ZERO));
}

#[test]
fn a_close_leaves_a_write_that_does_not_end_within_its_wait() {
    // The close waits 10 ms. "ab" is taken, and its write waits for a word that comes only once
    // the close returned, with "cd" in the buffer: the close, on the test's thread, returns all
    // the same, where a join of the worker would hang the test.
    let waited = Duration::from_millis(10);
    let GatedStream {
        writer,
        go,
        written,
        lost,
    } = GatedStream::start_bounded(StreamBounds {
        buffer: 8,
        kept_most: 0,
        close_wait: waited,
    });
    let sender = writer.sender();
    let shared = Arc::clone(&writer.shared);
    sender.put(b"ab");
    Spin::until("the worker takes the first piece", || {
        shared.state.lock().writing
    });
    sender.put(b"cd");
    let failure = writer.close();
    assert!(
        matches!(failure, Some(StreamError::Unwritten { waited: wait }) if wait == waited),
        "{failure:?}"
    );
    // The stream stopped: what its buffer held is dropped, and its failure was taken once.
    {
        let mut state = shared.state.lock();
        assert!(state.stopped);
        assert!(state.writing);
        assert!(state.bytes.is_empty());
        assert!(state.failure.take().is_none());
    }
    assert!(!sender.drain(Duration::ZERO));
    // The write that ends late writes its piece, and the worker it was left in ends with it.
    go.send(()).unwrap();
    Spin::until("the late write ends", || !shared.state.lock().writing);
    assert_eq!(*written.lock().unwrap(), b"ab");
    assert!(lost.lock().unwrap().is_empty());
}

/// A file that takes each write and refuses each flush.
#[derive(Debug)]
struct Unflushed;

impl Write for Unflushed {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::other("unflushed"))
    }
}

#[test]
fn a_failed_flush_is_taken_once_while_the_stream_runs() {
    let writer = StreamWriter::start(
        ThreadName::fixture("stream"),
        Unflushed,
        bounds(4),
        Box::new(|_| unreachable!("no piece is lost")),
    );
    assert!(writer.take_failure().is_none());
    let sender = writer.sender();
    sender.put(b"ab");
    assert!(!sender.drain(SETTLE));
    let failure = writer.take_failure().expect("the flush failed");
    assert!(matches!(&failure, StreamError::Flush(error) if error.to_string() == "unflushed"));
    // Taken, the failure is gone: the close gives none.
    assert!(writer.take_failure().is_none());
    assert!(writer.close().is_none());
}

#[test]
fn a_created_stream_is_its_users_only_and_empties_a_file_there() {
    let lost = |_: u64| unreachable!("no piece is lost");
    let test_dir = TestDir::new();
    let fresh = test_dir.path("fresh");
    drop(StreamWriter::create(ThreadName::fixture("stream"), &fresh, 16, lost).unwrap());
    assert_eq!(UserOnly::exposure_at(&fresh).unwrap(), None);
    assert_eq!(test_dir.read_text(Path::new("fresh")), "");
    // A file there is emptied before the stream's first piece.
    let kept = Path::new("kept");
    test_dir.write(kept, "old text");
    let writer = StreamWriter::create(
        ThreadName::fixture("stream"),
        &test_dir.path("kept"),
        16,
        lost,
    )
    .unwrap();
    let sender = writer.sender();
    sender.put(b"new");
    // Drained, the file holds the piece while the stream still runs.
    assert!(sender.drain(SETTLE));
    assert_eq!(test_dir.read_text(kept), "new");
    assert!(writer.close().is_none());
}
