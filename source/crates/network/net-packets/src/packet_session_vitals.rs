use core::time::Duration;

use campfire_vitals::{Counter, SampleWindow};
use serde::{Deserialize, Serialize};

use crate::new_reno::NewReno;
use crate::path_state::PathState;
use crate::rtt_estimator::RttEstimator;
use crate::sent_packets::{SentPackets, SentTotals};

/// What a packet session counts of its recovery, in every build: its packets sent, by kind, and
/// the payloads its window held back, the packets it dropped, and, read from its sent packets as
/// a sample takes them, the packets acknowledged and lost, the probes and the persistent
/// congestions (11-net-stack/packet-session.md, A packet session counts its recovery).
#[derive(Debug, Default, Clone)]
pub(crate) struct PacketSessionVitals {
    pub(crate) sent: Counter,
    pub(crate) pings: Counter,
    pub(crate) ack_only: Counter,
    /// Payloads the frame gave that no longer fit the window and were lost before their send.
    pub(crate) held_back: Counter,
    /// Packets of a number already opened, or below the ones the window waits for.
    pub(crate) duplicates: Counter,
    /// Packets whose header did not read or whose body was not its type's length.
    pub(crate) malformed: Counter,
    unauthentic: Counter,
    acked: Counter,
    lost: Counter,
    probes: Counter,
    persistent_congestions: Counter,
}

/// A packet session's vitals in a window, and its round trip and window as they stand.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PacketSessionSection {
    /// None before the first sample of the round trip.
    pub rtt: Option<RttSection>,
    pub window_bytes: u64,
    pub in_flight_bytes: u64,
    pub sent: u64,
    pub pings: u64,
    pub ack_only: u64,
    pub acked: u64,
    pub lost: u64,
    pub probes: u64,
    pub persistent_congestions: u64,
    pub held_back: u64,
    pub duplicates: u64,
    pub malformed: u64,
    pub unauthentic: u64,
}

/// A packet session's round trip as RFC 9002 §5 keeps it: its latest sample, its smoothed
/// estimate and its least sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RttSection {
    pub latest_ns: u64,
    pub smoothed_ns: u64,
    pub min_ns: u64,
}

/// What a packet session holds that its vitals read as they stand.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PacketSessionLevels<'a> {
    rtt: &'a RttEstimator,
    reno: &'a NewReno,
    sent: SentTotals,
    failed_opens: u64,
}

impl<'a> PacketSessionLevels<'a> {
    /// The levels of a packet session on `path`, which sent `sent` and failed `failed_opens`.
    pub(crate) const fn of(path: &'a PathState, sent: &SentPackets, failed_opens: u64) -> Self {
        Self {
            rtt: &path.rtt,
            reno: &path.reno,
            sent: sent.totals(),
            failed_opens,
        }
    }
}

impl PacketSessionVitals {
    /// The section of `window`, the totals its sent packets and its failed opens keep brought in
    /// first.
    pub(crate) fn take(
        &mut self,
        window: SampleWindow,
        levels: PacketSessionLevels<'_>,
    ) -> PacketSessionSection {
        self.advance(levels);
        self.section(levels, |counter| counter.take(window))
    }

    /// The counts since the packet session opened, as a bench reads them.
    #[cfg(feature = "internals")]
    pub(crate) fn lifetime(&mut self, levels: PacketSessionLevels<'_>) -> PacketSessionSection {
        self.advance(levels);
        self.section(levels, |counter| counter.total())
    }

    fn advance(&mut self, levels: PacketSessionLevels<'_>) {
        let SentTotals {
            acked,
            lost,
            probes,
            persistent_congestions,
        } = levels.sent;
        self.acked.advance_to(acked);
        self.lost.advance_to(lost);
        self.probes.advance_to(probes);
        self.persistent_congestions
            .advance_to(persistent_congestions);
        self.unauthentic.advance_to(levels.failed_opens);
    }

    fn section(
        &mut self,
        levels: PacketSessionLevels<'_>,
        mut read: impl FnMut(&mut Counter) -> u64,
    ) -> PacketSessionSection {
        let rtt = levels.rtt.min().map(|min| RttSection {
            latest_ns: nanos(levels.rtt.latest()),
            smoothed_ns: nanos(levels.rtt.smoothed()),
            min_ns: nanos(min),
        });
        PacketSessionSection {
            rtt,
            window_bytes: u64::try_from(levels.reno.window()).expect("a window fits 64 bits"),
            in_flight_bytes: u64::try_from(levels.reno.bytes_in_flight())
                .expect("the bytes in flight fit 64 bits"),
            sent: read(&mut self.sent),
            pings: read(&mut self.pings),
            ack_only: read(&mut self.ack_only),
            acked: read(&mut self.acked),
            lost: read(&mut self.lost),
            probes: read(&mut self.probes),
            persistent_congestions: read(&mut self.persistent_congestions),
            held_back: read(&mut self.held_back),
            duplicates: read(&mut self.duplicates),
            malformed: read(&mut self.malformed),
            unauthentic: read(&mut self.unauthentic),
        }
    }
}

/// A round trip in nanoseconds, which a `u64` holds for 584 years.
fn nanos(duration: Duration) -> u64 {
    u64::try_from(duration.as_nanos()).expect("a round trip under 584 years")
}
