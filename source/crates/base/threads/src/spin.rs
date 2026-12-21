use std::thread;
use std::time::{Duration, Instant};

/// A test's wait for what another thread does, where no condition variable tells it: the test's
/// thread yields until the thing holds, and a thread that never gets there fails the test by
/// name, where a loop with no bound would hang it until the runner ends it with no message.
#[derive(Debug)]
pub struct Spin;

impl Spin {
    /// How long a wait runs before it fails: far past what a thread takes to wake on a runner
    /// whose cores are all taken, and under the 30 s at which nextest ends a test.
    const BOUND: Duration = Duration::from_secs(10);

    /// Waits until `done` holds; panics, naming `what` it waited for, past the bound.
    pub fn until(what: &str, mut done: impl FnMut() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(
                start.elapsed() < Self::BOUND,
                "{what}, within {:?}",
                Self::BOUND
            );
            thread::yield_now();
        }
    }
}
