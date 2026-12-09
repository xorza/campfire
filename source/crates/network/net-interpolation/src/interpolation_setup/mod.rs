use core::time::Duration;

use bevy_ecs::prelude::*;
use bevy_reflect::Reflect;
use campfire_math::TickRate;
use campfire_net_core::TickSpan;
use campfire_net_sync::SyncSetup;

/// How far behind the newest state it holds a client draws its interpolated entities, and how
/// its timeline keeps that distance.
#[derive(Resource, Clone, Copy, Debug, Reflect)]
pub struct InterpolationSetup {
    /// The least delay interpolation applies: big enough that an interpolated entity always has
    /// a server snapshot to interpolate towards. [`Duration::ZERO`] leaves the delay to the ratio.
    min_delay: Duration,
    /// The delay as a ratio of the server's replication interval; 0 leaves the delay to
    /// `min_delay`.
    send_interval_ratio: f32,
    sync: SyncSetup,
}

impl Default for InterpolationSetup {
    /// Two send intervals, so one lost update still leaves a successor to interpolate to
    /// (11-net-stack/time.md, The interpolation delay is two send intervals).
    fn default() -> Self {
        Self::new(Duration::from_millis(5), 2.0, SyncSetup::default())
    }
}

impl InterpolationSetup {
    /// # Panics
    ///
    /// Unless `send_interval_ratio` is finite and not negative.
    pub fn new(min_delay: Duration, send_interval_ratio: f32, sync: SyncSetup) -> Self {
        assert!(
            send_interval_ratio.is_finite(),
            "the send interval ratio is not finite"
        );
        assert!(
            send_interval_ratio >= 0.0,
            "the send interval ratio is negative"
        );
        Self {
            min_delay,
            send_interval_ratio,
            sync,
        }
    }

    pub const fn sync(&self) -> &SyncSetup {
        &self.sync
    }

    /// How far behind the newest state it can hold the timeline runs, in ticks, on a link of
    /// this `jitter` whose sender replicates each `send_interval`: the delay and the jitter
    /// margin of [`Self::sync`].
    pub(crate) fn lag(
        &self,
        send_interval: Duration,
        jitter: Duration,
        rate: TickRate,
    ) -> TickSpan {
        self.delay(send_interval, rate) + self.sync.jitter_margin_span(jitter, rate)
    }

    /// `max(max(send_interval, one tick) * ratio, min_delay)`, in ticks, saturated at the largest
    /// span: a sender that replicates each frame still sends a state a tick at most, as its
    /// states change with its ticks.
    fn delay(&self, send_interval: Duration, rate: TickRate) -> TickSpan {
        let interval = send_interval.max(rate.period());
        let by_ratio = interval.as_secs_f64() * f64::from(self.send_interval_ratio);
        let by_ratio = Duration::try_from_secs_f64(by_ratio).unwrap_or(Duration::MAX);
        TickSpan::from_duration(by_ratio.max(self.min_delay), rate)
    }
}

#[cfg(test)]
mod tests;
