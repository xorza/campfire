use std::panic::{self, AssertUnwindSafe};
use std::time::Instant;

use super::*;

#[test]
fn each_job_comes_back_with_its_answer_and_its_buffer_is_reused() {
    // The worker sums the job's numbers; the caller refills the buffer it gave back.
    let mut exchange: Exchange<Vec<u32>, u32> =
        Exchange::start(ThreadName::fixture("sums"), |job: &mut Vec<u32>| {
            job.iter().sum()
        });
    assert!(!exchange.is_pending());
    assert_eq!(exchange.take(), None);
    assert_eq!(exchange.wait(), None);
    exchange.send(|job| job.extend([1, 2, 3]));
    assert!(exchange.is_pending());
    assert_eq!(exchange.wait(), Some(6));
    assert!(!exchange.is_pending());
    let buffer = exchange.spare.as_ptr();
    let capacity = exchange.spare.capacity();
    exchange.send(|job| {
        assert_eq!(*job, [1, 2, 3]);
        job.clear();
        job.push(10);
    });
    let answer = loop {
        if let Some(answer) = exchange.take() {
            break answer;
        }
    };
    assert_eq!(answer, 10);
    assert_eq!(
        (exchange.spare.as_ptr(), exchange.spare.capacity()),
        (buffer, capacity)
    );
    // A job filled beforehand goes as it is, and the caller keeps the buffer given back last.
    let given = exchange.send_filled(vec![4, 5]);
    assert_eq!((given.as_ptr(), given.capacity()), (buffer, capacity));
    assert_eq!(given, [10]);
    assert_eq!(exchange.wait(), Some(9));
    assert_eq!(exchange.spare, [4, 5]);
}

#[test]
#[should_panic(expected = "one job at a time")]
fn a_second_job_before_the_first_answer_is_refused() {
    let mut exchange: Exchange<u32, u32> =
        Exchange::start(ThreadName::fixture("one"), |job: &mut u32| *job);
    exchange.send(|job| *job = 1);
    exchange.send(|job| *job = 2);
}

#[test]
fn a_worker_that_panicked_passes_its_panic_to_the_next_call_that_needs_it() {
    let panics = || {
        Exchange::<u32, u32>::start(ThreadName::fixture("panics"), |job: &mut u32| {
            if *job == 0 {
                panic::panic_any(5_u32);
            }
            *job
        })
    };
    let payload = |run: &mut dyn FnMut()| {
        let passed = panic::catch_unwind(AssertUnwindSafe(run)).unwrap_err();
        passed.downcast_ref::<u32>().copied()
    };
    // The answer it never gives: the wait passes its panic on.
    let mut exchange = panics();
    exchange.send(|job| *job = 0);
    assert_eq!(
        payload(&mut || {
            let _ = exchange.wait();
        }),
        Some(5)
    );
    // A take, once it ended: the answers' channel is closed.
    let mut exchange = panics();
    exchange.send(|job| *job = 0);
    assert_eq!(
        payload(&mut || { while exchange.take().is_none() {} }),
        Some(5)
    );
}

#[test]
fn a_bounded_wait_gives_the_answer_in_time_and_none_past_its_bound() {
    // The worker waits for the word on a job of 0, and answers each job with the next number.
    let (word, wait) = mpsc::channel::<()>();
    let mut exchange: Exchange<u32, u32> =
        Exchange::start(ThreadName::fixture("waits"), move |job: &mut u32| {
            if *job == 0 {
                wait.recv().unwrap();
            }
            *job + 1
        });
    let long = Duration::from_secs(10);
    assert_eq!(exchange.wait_within(long), Ok(None));
    exchange.send(|job| *job = 4);
    assert_eq!(exchange.wait_within(long), Ok(Some(5)));
    // The worker is at its job past the bound: the wait takes its bound, no less, and the job
    // stays the exchange's, whose answer a later wait takes.
    exchange.send(|job| *job = 0);
    let bound = Duration::from_millis(20);
    let start = Instant::now();
    assert_eq!(
        exchange.wait_within(bound),
        Err(Unanswered { waited: bound })
    );
    assert!(start.elapsed() >= bound);
    assert!(exchange.is_pending());
    word.send(()).unwrap();
    assert_eq!(exchange.wait_within(long), Ok(Some(1)));
}

#[test]
fn an_exchange_whose_holder_left_it_drops_while_its_worker_is_at_its_job() {
    let (word, wait) = mpsc::channel::<()>();
    let mut exchange: Exchange<u32, u32> =
        Exchange::start(ThreadName::fixture("left"), move |job: &mut u32| {
            wait.recv().ok();
            *job
        });
    exchange.send(|job| *job = 1);
    let bound = Duration::from_millis(1);
    assert_eq!(
        exchange.wait_within(bound),
        Err(Unanswered { waited: bound })
    );
    exchange.leave();
    drop(exchange);
    drop(word);
}
