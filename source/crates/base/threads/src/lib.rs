//! How the engine runs threads of its own: each a job of one list, started as a named worker
//! that its holder joins, with the lock that holds what a worker and its holder share
//! (02-engine-core.md, Threads are a crate of their own). It depends on no engine crate.

#![expect(
    clippy::disallowed_methods,
    reason = "the one crate that starts threads, which clippy.toml denies the others"
)]

mod bounded_call;
mod exchange;
mod job;
mod latest_writer;
mod parallel;
#[cfg(feature = "internals")]
mod race;
#[cfg(feature = "internals")]
mod spin;
mod thread_name;
mod unanswered;
mod worker;
mod worker_lock;

pub use crate::bounded_call::BoundedCall;
pub use crate::exchange::Exchange;
pub use crate::job::Job;
pub use crate::latest_writer::{CloseWait, LatestWriter, WriterKeeps};
pub use crate::parallel::Parallel;
pub use crate::thread_name::ThreadName;
pub use crate::unanswered::Unanswered;
pub use crate::worker::{JoinOutcome, Worker, WorkerWatch};
pub use crate::worker_lock::WorkerLock;

/// What a test runs on threads of its own, and how it waits for one: racers released at once,
/// and a wait with a bound.
#[cfg(feature = "internals")]
pub mod internals {
    pub use crate::race::Race;
    pub use crate::spin::Spin;
}
