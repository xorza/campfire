use core::time::Duration;

use crate::bandwidth_limit::BandwidthLimit;
use crate::rtt_estimator::GRANULARITY;

/// How a packet session proves it lives, how long a silent one lasts, and how fast it sends
/// (11-net-stack/packet-session.md, The keep-alive and the idle timeout are the packet session's;
/// 11-net-stack/testing.md, The packet session times a silent peer out, on every IO). Its times
/// come checked from `new`, the one way to one (11-net-stack/packet-session.md, A setup's times
/// are checked as it is made).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketSessionSetup {
    keep_alive: Duration,
    idle_timeout: Duration,
    bandwidth: Option<BandwidthLimit>,
}

impl PacketSessionSetup {
    /// The longest idle timeout, a day: past every pause a link is meant to outlast, and far
    /// under the 584 years an `Instant` spans, so a deadline of it is an `Instant` at any moment
    /// of an app's life.
    pub const MAX_IDLE: Duration = Duration::from_hours(24);

    /// A packet session that sent nothing for `keep_alive` sends a `Ping`, and one that heard
    /// nothing authentic for `idle_timeout` ends with `TimedOut`; no rate below the window.
    ///
    /// # Panics
    ///
    /// Unless the timers' granularity `<= keep_alive < idle_timeout <= MAX_IDLE`, in a constant
    /// at compile time: a keep-alive of no time is due again as soon as it is sent, one no more
    /// often than the idle timeout lets a quiet packet session time out, and an idle timeout
    /// past the bound overflows the deadline it is added to.
    pub const fn new(keep_alive: Duration, idle_timeout: Duration) -> Self {
        assert!(
            keep_alive.as_nanos() >= GRANULARITY.as_nanos(),
            "a keep-alive under the timers' granularity is due again as soon as it is sent"
        );
        assert!(
            keep_alive.as_nanos() < idle_timeout.as_nanos(),
            "a keep-alive less often than the idle timeout lets a quiet packet session time out"
        );
        assert!(
            idle_timeout.as_nanos() <= Self::MAX_IDLE.as_nanos(),
            "an idle timeout is a day at most"
        );
        Self {
            keep_alive,
            idle_timeout,
            bandwidth: None,
        }
    }

    /// The setup that sends its payloads at `limit`, below its congestion window.
    #[must_use]
    pub const fn with_bandwidth(self, limit: BandwidthLimit) -> Self {
        Self {
            bandwidth: Some(limit),
            ..self
        }
    }

    /// A packet session that sent nothing for this long sends a `Ping`.
    pub const fn keep_alive(&self) -> Duration {
        self.keep_alive
    }

    /// A packet session that heard nothing authentic for this long ends with `TimedOut`.
    pub const fn idle_timeout(&self) -> Duration {
        self.idle_timeout
    }

    /// The rate the packet session sends its payloads at, below its congestion window; `None`
    /// for the window alone.
    pub(crate) const fn bandwidth(&self) -> Option<BandwidthLimit> {
        self.bandwidth
    }
}

impl Default for PacketSessionSetup {
    /// A keep-alive each second, a loss after 5 s, and no rate below the window.
    fn default() -> Self {
        Self::new(Duration::from_secs(1), Duration::from_secs(5))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    /// Each bound builds: a keep-alive of the granularity, 1 ms, an idle timeout one nanosecond
    /// past its keep-alive, and one of a day.
    #[test]
    fn a_setup_takes_each_bound_of_its_times() {
        let least = PacketSessionSetup::new(GRANULARITY, ms(1) + Duration::from_nanos(1));
        assert_eq!(least.keep_alive(), ms(1));
        assert_eq!(least.idle_timeout(), Duration::from_nanos(1_000_001));
        let most = PacketSessionSetup::new(ms(1), PacketSessionSetup::MAX_IDLE);
        assert_eq!(most.idle_timeout().as_secs(), 86_400);
        assert_eq!(most.bandwidth(), None);
        let limit = BandwidthLimit::new(1_000);
        assert_eq!(most.with_bandwidth(limit).bandwidth(), Some(limit));
        assert_eq!(
            PacketSessionSetup::default(),
            PacketSessionSetup::new(ms(1_000), ms(5_000))
        );
    }

    #[test]
    #[should_panic(expected = "a keep-alive under the timers' granularity")]
    fn a_setup_refuses_a_keep_alive_under_the_granularity() {
        let _ = PacketSessionSetup::new(GRANULARITY - Duration::from_nanos(1), ms(5_000));
    }

    #[test]
    #[should_panic(expected = "a keep-alive less often than the idle timeout")]
    fn a_setup_refuses_a_keep_alive_as_long_as_its_idle_timeout() {
        let _ = PacketSessionSetup::new(ms(5_000), ms(5_000));
    }

    #[test]
    #[should_panic(expected = "an idle timeout is a day at most")]
    fn a_setup_refuses_an_idle_timeout_past_a_day() {
        let _ = PacketSessionSetup::new(
            ms(1_000),
            PacketSessionSetup::MAX_IDLE + Duration::from_nanos(1),
        );
    }
}
