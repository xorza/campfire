use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc;

use super::*;
use crate::spin::Spin;

#[test]
fn a_worker_passes_its_panic_on_when_dropped() {
    let worker = Worker::start(ThreadName::fixture("panics"), || panic::panic_any(7_u32));
    let passed = panic::catch_unwind(AssertUnwindSafe(|| drop(worker))).unwrap_err();
    assert_eq!(passed.downcast_ref::<u32>(), Some(&7));
}

#[test]
fn a_check_passes_on_the_panic_of_a_worker_that_ended_and_does_nothing_while_it_runs() {
    // Running, the worker waits for the word to panic: a check passes nothing on.
    let (go, wait) = mpsc::channel::<()>();
    let mut worker = Worker::start(ThreadName::fixture("waits"), move || {
        wait.recv().unwrap();
        panic::panic_any(9_u32);
    });
    worker.check();
    go.send(()).unwrap();
    Spin::until("the worker's thread ends at its panic", || {
        worker.thread.as_ref().unwrap().is_finished()
    });
    let passed = panic::catch_unwind(AssertUnwindSafe(|| worker.check())).unwrap_err();
    assert_eq!(passed.downcast_ref::<u32>(), Some(&9));
}

#[test]
fn a_left_worker_drops_while_its_thread_waits() {
    // The thread waits for a word that never comes, as a read of an input that stays open, or a
    // write to a disk that stopped; the drop returns, and the thread ends with the test's
    // process. One is left from its start, the other by its holder, which gave up on it.
    for from_the_start in [true, false] {
        let (word, wait) = mpsc::channel::<()>();
        let run = move || {
            wait.recv().ok();
        };
        let worker = if from_the_start {
            Worker::start_left(ThreadName::fixture("left"), run)
        } else {
            let mut worker = Worker::start(ThreadName::fixture("left"), run);
            worker.leave();
            worker
        };
        drop(worker);
        drop(word);
    }
}
