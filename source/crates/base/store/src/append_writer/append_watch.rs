use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use campfire_vitals::{HistogramSummary, PeakSummary, SampleWindow};
use serde::{Deserialize, Serialize};

use crate::append_writer::AppendShared;
use crate::append_writer::error::AppendError;
use crate::append_writer::slow_sync::SlowSync;

/// What another part of the program sees of an append writer: how many of its records are
/// durable, its failure, and its vitals.
#[derive(Debug, Clone)]
pub struct AppendWatch(pub(super) Arc<AppendShared>);

/// An append writer in a window: the records and bytes its holder appended, the time of each
/// sync, and the most bytes its worker had not taken, against the bound past which it stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppendSection {
    pub records: u64,
    pub bytes: u64,
    pub syncs_ns: Option<HistogramSummary>,
    pub behind: PeakSummary,
}

impl AppendWatch {
    /// How many records the writer synced.
    pub fn durable(&self) -> u64 {
        self.0.durable.load(Ordering::Acquire)
    }

    /// Whether the writer synced every record appended so far, or stopped at a failure, after
    /// which it keeps none.
    pub fn is_settled(&self) -> bool {
        let state = self.0.state.lock();
        state.stopped || self.durable() == state.records.total()
    }

    /// The writer in `window`.
    pub fn take_vitals(&self, window: SampleWindow) -> AppendSection {
        let mut state = self.0.state.lock();
        let behind = u64::try_from(state.bytes.len()).expect("bytes fit 64 bits");
        AppendSection {
            records: state.records.take(window),
            bytes: state.appended_bytes.take(window),
            syncs_ns: state.syncs_ns.take(window),
            behind: state.behind.take(window, behind),
        }
    }

    /// The failure that stopped the writer, the first time it is asked after the failure; none
    /// before it, and after. A write and its sync that run past `AppendWriter::HUNG_SYNC` as it
    /// is asked stop the writer, so a holder that asks each frame sees a hung disk.
    pub fn take_failure(&self) -> Option<AppendError> {
        self.0.take_failure(Instant::now())
    }

    /// The slowest sync since the last call, when one was slow.
    pub fn take_slow_sync(&self) -> Option<SlowSync> {
        self.0.state.lock().slow.take()
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    use crate::append_writer::append_watch::AppendWatch;

    impl AppendWatch {
        /// Waits until the writer is settled, as `is_settled` says, or `timeout` passes; whether
        /// it settled. A test that reads what the writer wrote waits here, not in a loop of sleeps.
        pub fn wait_settled(&self, timeout: Duration) -> bool {
            let shared = &self.0;
            shared.state.wait_for(&shared.settled, timeout, |state| {
                state.stopped || shared.durable.load(Ordering::Acquire) == state.records.total()
            })
        }
    }
}
