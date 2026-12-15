use core::time::Duration;

use campfire_vitals::{Counter, Histogram, HistogramSummary, SampleWindow};
use serde::{Deserialize, Serialize};

use crate::datagram_io::{Datagram, Outbound};

/// What an endpoint counts of its wire and its lock, which its core holds, as each hold of the lock
/// and each pass that the lock's holder ran add to them (11-net-stack/layering.md, The wire is
/// counted in the core; 11-net-stack/layering.md, The endpoint's lock times its contended waits).
#[derive(Debug, Default, Clone)]
pub(crate) struct EndpointVitals {
    received: WireVitals,
    sent: WireVitals,
    /// Each pass's time, from its first read to its last send.
    pass_ns: Histogram,
    /// Each wait for the lock that its first try did not spare.
    lock_wait_ns: Histogram,
    /// The IO thread's waits that ended, by a datagram, a deadline or a wake.
    wakes: Counter,
}

#[derive(Debug, Default, Clone)]
struct WireVitals {
    datagrams: Counter,
    bytes: Counter,
    sizes: Histogram,
}

/// An endpoint's vitals in a window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndpointSection {
    pub received: WireSection,
    pub sent: WireSection,
    pub pass_ns: Option<HistogramSummary>,
    pub lock_wait_ns: Option<HistogramSummary>,
    pub wakes: u64,
}

/// The datagrams of one direction in a window: their count, their bytes and their sizes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireSection {
    pub datagrams: u64,
    pub bytes: u64,
    pub sizes: Option<HistogramSummary>,
}

impl EndpointVitals {
    pub(crate) fn received(&mut self, datagrams: &[Datagram]) {
        for datagram in datagrams {
            self.received.record(datagram.payload.len());
        }
    }

    pub(crate) fn sent(&mut self, outbound: &[Outbound]) {
        for datagram in outbound {
            self.sent.record(datagram.datagram.len());
        }
    }

    pub(crate) fn passed(&mut self, time: Duration) {
        self.pass_ns.record(nanos(time));
    }

    pub(crate) fn waited_for_lock(&mut self, time: Duration) {
        self.lock_wait_ns.record(nanos(time));
    }

    pub(crate) const fn woke(&mut self) {
        self.wakes.add(1);
    }

    pub(crate) fn take(&mut self, window: SampleWindow) -> EndpointSection {
        EndpointSection {
            received: self.received.take(window),
            sent: self.sent.take(window),
            pass_ns: self.pass_ns.take(window),
            lock_wait_ns: self.lock_wait_ns.take(window),
            wakes: self.wakes.take(window),
        }
    }
}

impl WireVitals {
    fn record(&mut self, len: usize) {
        let len = u64::try_from(len).expect("a datagram's length fits 64 bits");
        self.datagrams.add(1);
        self.bytes.add(len);
        self.sizes.record(len);
    }

    fn take(&mut self, window: SampleWindow) -> WireSection {
        WireSection {
            datagrams: self.datagrams.take(window),
            bytes: self.bytes.take(window),
            sizes: self.sizes.take(window),
        }
    }
}

/// A time in nanoseconds, saturated past 584 years.
fn nanos(time: Duration) -> u64 {
    u64::try_from(time.as_nanos()).unwrap_or(u64::MAX)
}
