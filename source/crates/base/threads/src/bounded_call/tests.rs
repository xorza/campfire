use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use super::*;
use crate::spin::Spin;

#[test]
fn a_call_gives_its_answer_in_time_and_none_past_its_bound() {
    let call = BoundedCall::start(ThreadName::fixture("answers"), || 6 * 7);
    assert_eq!(call.wait_within(Duration::from_secs(10)), Ok(42));

    // The call waits for a word that comes after the bound: the wait takes its bound, no less,
    // and the thread, left, ends its call once the word came.
    let (word, wait) = mpsc::channel::<()>();
    let ended = Arc::new(AtomicBool::new(false));
    let raise = Arc::clone(&ended);
    let call = BoundedCall::start(ThreadName::fixture("blocked"), move || {
        wait.recv().ok();
        raise.store(true, Ordering::Relaxed);
    });
    let bound = Duration::from_millis(20);
    let start = Instant::now();
    assert_eq!(call.wait_within(bound), Err(Unanswered { waited: bound }));
    assert!(start.elapsed() >= bound);
    assert!(!ended.load(Ordering::Relaxed));
    drop(word);
    Spin::until("the call left ends at the word", || {
        ended.load(Ordering::Relaxed)
    });
}

#[test]
fn a_call_that_panicked_passes_its_panic_to_the_wait() {
    let call = BoundedCall::<u32>::start(ThreadName::fixture("panics"), || panic::panic_any(4_u32));
    let passed = panic::catch_unwind(AssertUnwindSafe(|| {
        let _ = call.wait_within(Duration::from_secs(10));
    }))
    .unwrap_err();
    assert_eq!(passed.downcast_ref::<u32>(), Some(&4));
}
