use std::sync::{Mutex, mpsc};

use super::*;
use crate::spin::Spin;

/// How long a test waits for a writer's worker before it fails.
const SETTLE: Duration = Duration::from_secs(10);

/// A writer's keeping of `most` values, whose close waits `wait` and keeps 1,000 more than the
/// milliseconds it waited of a value left unwritten.
const fn keeps(most: usize, wait: Duration) -> WriterKeeps<u32> {
    WriterKeeps {
        most: NonZeroUsize::new(most).unwrap(),
        close: CloseWait {
            wait,
            unwritten: |waited| 1000 + waited.as_millis() as u32,
        },
    }
}

/// A worker's write into `written`, after the test's word for each write from the sender it
/// gives back; odd values fail.
fn gated(
    written: &Arc<Mutex<Vec<u32>>>,
) -> (
    mpsc::Sender<()>,
    impl FnMut(&u32) -> Result<(), u32> + Send + 'static,
) {
    let (go, gate) = mpsc::channel::<()>();
    let into = Arc::clone(written);
    let write = move |value: &u32| {
        gate.recv().unwrap();
        into.lock().unwrap().push(*value);
        if value % 2 == 1 { Err(*value) } else { Ok(()) }
    };
    (go, write)
}

#[test]
fn the_newest_value_replaces_one_not_written_and_the_newest_failure_is_taken_once() {
    let written = Arc::new(Mutex::new(Vec::new()));
    let (go, write) = gated(&written);
    let writer = LatestWriter::start(ThreadName::fixture("latest"), write, keeps(1, SETTLE));
    // 1 is taken at once and waits for its word; 2 and 3 come while it waits, so 3 replaces 2.
    writer.give(1);
    Spin::until("the worker takes 1", || {
        writer.shared.latest.lock().pending.is_empty()
    });
    writer.give(2);
    writer.give(3);
    // The writer is not settled while a write waits for its word, however long the wait.
    assert!(!writer.wait_settled(Duration::ZERO));
    go.send(()).unwrap();
    go.send(()).unwrap();
    assert!(writer.wait_settled(Duration::from_secs(5)));
    assert_eq!(writer.shared.latest.lock().failure, Some(3));
    // Both failed, and 3's failure replaced 1's, as the newest: it is taken once.
    assert_eq!(*written.lock().unwrap(), [1, 3]);
    assert_eq!(writer.take_failure(), Some(3));
    assert_eq!(writer.take_failure(), None);
    // 2 is the one value skipped.
    assert_eq!(writer.skipped(), 1);
    // Closed, the writer writes the value it holds, and gives back its failure, which a failure
    // stops nothing before: 4 is written, then 5, which fails.
    writer.give(4);
    go.send(()).unwrap();
    Spin::until("the worker takes 4", || {
        writer.shared.latest.lock().pending.is_empty()
    });
    writer.give(5);
    go.send(()).unwrap();
    assert_eq!(writer.close(), Some(5));
    assert_eq!(*written.lock().unwrap(), [1, 3, 4, 5]);
}

#[test]
fn a_writer_of_several_values_writes_them_in_order_and_drops_the_oldest_past_its_most() {
    // Of a writer that keeps 2: 1 is taken at once and waits for its word; 2, 4 and 6 come while
    // it waits, so 6 drops 2, and 4 and 6 follow 1, in their order.
    let written = Arc::new(Mutex::new(Vec::new()));
    let (go, write) = gated(&written);
    let writer = LatestWriter::start(ThreadName::fixture("latest"), write, keeps(2, SETTLE));
    writer.give(1);
    Spin::until("the worker takes 1", || {
        writer.shared.latest.lock().pending.is_empty()
    });
    for value in [2, 4, 6] {
        writer.give(value);
    }
    assert_eq!(writer.skipped(), 1);
    for _ in 0..3 {
        go.send(()).unwrap();
    }
    assert!(writer.wait_settled(Duration::from_secs(5)));
    assert_eq!(*written.lock().unwrap(), [1, 4, 6]);
    // Its close writes each it holds: 8 and 10 both.
    writer.give(8);
    writer.give(10);
    go.send(()).unwrap();
    go.send(()).unwrap();
    assert_eq!(writer.close(), Some(1));
    assert_eq!(*written.lock().unwrap(), [1, 4, 6, 8, 10]);
}

#[test]
fn a_close_leaves_a_write_that_does_not_end_within_its_wait() {
    // The close waits 10 ms. 1 is taken, and its write waits for a word that comes only once
    // the close returned, with 2 held: the close, on the test's thread, returns all the same,
    // where a join of the worker would hang the test, with the wait's failure, 1,000 + 10.
    let (go, gate) = mpsc::channel::<()>();
    let written = Arc::new(Mutex::new(Vec::new()));
    let into = Arc::clone(&written);
    let write = move |value: &u32| {
        gate.recv().unwrap();
        into.lock().unwrap().push(*value);
        Ok(())
    };
    let wait = Duration::from_millis(10);
    let writer = LatestWriter::start(ThreadName::fixture("latest"), write, keeps(1, wait));
    let shared = Arc::clone(&writer.shared);
    writer.give(1);
    Spin::until("the worker takes 1", || shared.latest.lock().writing);
    writer.give(2);
    assert_eq!(writer.close(), Some(1010));
    // The value it held is dropped; the write that ends late writes its own, and its worker
    // ends with it.
    assert!(shared.latest.lock().pending.is_empty());
    go.send(()).unwrap();
    Spin::until("the late write ends", || !shared.latest.lock().writing);
    assert_eq!(*written.lock().unwrap(), [1]);
}

#[test]
fn a_close_of_several_writers_waits_once_for_them_all() {
    // Two writers whose closes wait 200 ms each, each inside a write that ends only once the
    // close returned: closed together they return after one wait, 200 ms, where closes one after
    // another would take two, 400 ms; each is left with the wait's failure, 1,000 + 200.
    let wait = Duration::from_millis(200);
    let written = Arc::new(Mutex::new(Vec::new()));
    let [(go_a, write_a), (go_b, write_b)] = [gated(&written), gated(&written)];
    let writers = [
        LatestWriter::start(ThreadName::fixture("latest"), write_a, keeps(1, wait)),
        LatestWriter::start(ThreadName::fixture("latest"), write_b, keeps(1, wait)),
    ];
    let shared = writers.each_ref().map(|writer| Arc::clone(&writer.shared));
    for (writer, shared) in writers.iter().zip(&shared) {
        writer.give(2);
        Spin::until("the worker takes 2", || shared.latest.lock().writing);
        writer.give(4);
    }
    let start = Instant::now();
    LatestWriter::close_all(writers.into());
    let closed = start.elapsed();
    assert!(closed >= wait, "{closed:?}");
    assert!(closed < wait * 2, "{closed:?}");
    for shared in &shared {
        let latest = shared.latest.lock();
        assert!(latest.pending.is_empty());
        assert_eq!(latest.failure, Some(1200));
    }
    go_a.send(()).unwrap();
    go_b.send(()).unwrap();
    for shared in &shared {
        Spin::until("the late write ends", || !shared.latest.lock().writing);
    }
    assert_eq!(*written.lock().unwrap(), [2, 2]);
}
