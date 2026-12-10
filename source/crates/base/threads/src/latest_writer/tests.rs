use core::time::Duration;
use std::sync::{Mutex, mpsc};

use super::*;
use crate::spin::Spin;

#[test]
fn the_newest_value_replaces_one_not_written_and_the_newest_failure_is_taken_once() {
    // The worker writes into `written`, after the test's word for each write; odd values fail.
    let (go, gate) = mpsc::channel::<()>();
    let written = Arc::new(Mutex::new(Vec::new()));
    let into = Arc::clone(&written);
    let writer = LatestWriter::start(ThreadName::fixture("latest"), move |value: &u32| {
        gate.recv().unwrap();
        into.lock().unwrap().push(*value);
        if value % 2 == 1 { Err(*value) } else { Ok(()) }
    });
    // 1 is taken at once and waits for its word; 2 and 3 come while it waits, so 3 replaces 2.
    writer.give(1);
    Spin::until("the worker takes 1", || {
        writer.shared.latest.lock().newest.is_none()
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
    // Closed, the writer writes the value it holds, and gives back its failure, which a failure
    // stops nothing before: 4 is written, then 5, which fails.
    writer.give(4);
    go.send(()).unwrap();
    Spin::until("the worker takes 4", || {
        writer.shared.latest.lock().newest.is_none()
    });
    writer.give(5);
    go.send(()).unwrap();
    assert_eq!(writer.close(), Some(5));
    assert_eq!(*written.lock().unwrap(), [1, 3, 4, 5]);
}
