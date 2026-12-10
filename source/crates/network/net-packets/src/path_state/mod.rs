use campfire_net_core::Instant;

use crate::new_reno::NewReno;
use crate::rtt_estimator::RttEstimator;

/// What a packet session learned of the path to its peer: its round trip and its congestion
/// window, which a path to another host starts again (11-net-stack/packet-session.md, A path to
/// another host starts its RTT and window again).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PathState {
    pub(crate) rtt: RttEstimator,
    pub(crate) reno: NewReno,
    /// When the path took over from another, `None` for a packet session's first.
    since: Option<Instant>,
}

impl PathState {
    /// The state of a path that takes over at `now` and that nothing is known of yet. It keeps
    /// the bytes in flight, whose packets still leave the flight as each is acknowledged or
    /// lost, and neither grows nor halves its window by them, nor samples them: they went the
    /// path before (RFC 9000 §9.4, "packets sent on the old path MUST NOT contribute to
    /// congestion control or RTT estimation for the new path").
    pub(crate) fn restarted(&self, now: Instant) -> Self {
        Self {
            rtt: RttEstimator::default(),
            reno: self.reno.restarted(now),
            since: Some(now),
        }
    }

    /// Whether a packet sent at `sent_at` went this path, and its acknowledgement samples it.
    pub(crate) fn carried(&self, sent_at: Instant) -> bool {
        self.since.is_none_or(|since| sent_at > since)
    }
}

#[cfg(test)]
mod tests;
