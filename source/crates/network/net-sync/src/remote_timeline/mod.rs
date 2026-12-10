use core::num::NonZeroU32;
use core::time::Duration;

use bevy_ecs::prelude::*;
use campfire_math::TickRate;
use campfire_net_connection::Connected;
use campfire_net_core::NetTick;
use campfire_net_core::PositiveTickSpan;
use campfire_net_core::TickInstant;
use campfire_net_core::TickSpan;
use campfire_net_link::Linked;
use campfire_net_timeline::Clock;
use campfire_net_timeline::TimelineRate;
use campfire_net_transport::PacketReceived;
use tracing::{debug, trace};

use crate::link_estimate::LinkEstimate;
use crate::link_estimator::LinkEstimator;

/// How a [`RemoteTimeline`] takes a sample far from its estimate.
#[derive(Debug, Clone, Copy)]
pub struct RemoteTimelineSetup {
    /// The least distance of a sample from the estimate that steps the estimate to it, where
    /// four of the link's jitters are less (11-net-stack/time.md, The remote estimate steps past a
    /// threshold and slews inside it).
    pub step: PositiveTickSpan,
}

impl Default for RemoteTimelineSetup {
    fn default() -> Self {
        Self {
            step: PositiveTickSpan::from_ticks(2),
        }
    }
}

/// What a packet's sample did to a [`RemoteTimeline`]'s estimate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RemoteCorrection {
    /// The estimate started at the sample.
    First,
    /// The estimate moved a part of the way to the sample.
    Slewed,
    /// The estimate moved to the sample, by this span.
    Stepped(TickSpan),
}

/// This peer's estimate of the remote peer's timeline, from the instants its packets carry and
/// the link's latency: it advances with the app's clock between two packets.
#[derive(Component, Debug, Default)]
pub struct RemoteTimeline {
    setup: RemoteTimelineSetup,
    /// The remote's present.
    estimate: TickInstant,
    /// The latest instant a packet of the remote peer carried: its tick and its overstep as it
    /// sent the packet.
    last_received: Option<TickInstant>,
    /// Whether a packet of the remote peer arrived this frame.
    received_packet: bool,
}

impl RemoteTimeline {
    pub fn new(setup: RemoteTimelineSetup) -> Self {
        Self {
            setup,
            ..Self::default()
        }
    }

    /// The remote's present, as estimated.
    pub const fn current_estimate(&self) -> TickInstant {
        self.estimate
    }

    /// The instant of the newest state this peer can hold: the remote's present less the link's
    /// one-way latency, which a state sent now takes to arrive (11-net-stack/time.md, The
    /// interpolation objective is anchored to the newest data).
    pub fn newest_data(&self, link: LinkEstimate, rate: TickRate) -> TickInstant {
        self.estimate - one_way(link, rate)
    }

    /// The tick of the latest packet received from the remote peer, or `None` before the first.
    pub fn last_received_tick(&self) -> Option<NetTick> {
        self.last_received.map(TickInstant::tick)
    }

    /// Whether a packet arrived this frame, which a timeline may sync on.
    pub const fn has_received_packet(&self) -> bool {
        self.received_packet
    }

    /// Takes the instant a packet carried, `remote`, its sender's as it sent the packet, which is
    /// one latency behind the remote's present at the receipt. The first sample starts the
    /// estimate; one farther from the estimate than both [`RemoteTimelineSetup::step`] and four
    /// of the link's jitters steps it there, as a remote that stood or jumped is no noise; a
    /// nearer one moves it by [`ema_gain`]. `None` for a packet older than the latest taken.
    pub(crate) fn update(
        &mut self,
        remote: TickInstant,
        link: LinkEstimate,
        rate: TickRate,
    ) -> Option<RemoteCorrection> {
        if self.last_received.is_some_and(|latest| remote < latest) {
            return None;
        }
        self.received_packet = true;
        let sample = remote + one_way(link, rate);
        let correction = if self.last_received.replace(remote).is_none() {
            self.estimate = sample;
            RemoteCorrection::First
        } else {
            let error = sample - self.estimate;
            let noise = PositiveTickSpan::from_duration(link.jitter() * 4, rate);
            if error.unsigned_abs() > self.setup.step.max(noise) {
                self.estimate = sample;
                RemoteCorrection::Stepped(error)
            } else {
                self.estimate =
                    self.estimate + error.mul_ratio(ema_gain(link.jitter()), EMA_GAIN_DENOMINATOR);
                RemoteCorrection::Slewed
            }
        };
        trace!(
            target: "campfire_net_debug::sync",
            kind = "remote_estimate_update",
            remote_tick = remote.tick().get(),
            estimated_tick = self.estimate.tick().get(),
            ?link,
            ?sample,
            ?correction,
            "remote timeline estimate updated"
        );
        Some(correction)
    }

    /// Starts the estimate again, and keeps the setup.
    fn reset(&mut self) {
        *self = Self::new(self.setup);
    }

    /// A new connection starts its estimate again.
    pub(crate) fn handle_connect(
        trigger: On<'_, '_, Add<Connected>>,
        mut query: Query<'_, '_, &mut Self>,
    ) {
        if let Ok(mut timeline) = query.get_mut(trigger.entity) {
            timeline.reset();
        }
    }

    /// Updates the remote timeline estimate from the remote tick that each received packet carries,
    /// once the link has a latency estimate.
    pub(crate) fn update_from_packet(
        trigger: On<'_, '_, PacketReceived>,
        tick_rate: Res<'_, TimelineRate>,
        mut query: Query<'_, '_, (&mut Self, &LinkEstimator)>,
    ) {
        let Ok((mut timeline, estimator)) = query.get_mut(trigger.entity) else {
            return;
        };
        trace!(
            target: "campfire_net_debug::timeline",
            kind = "packet_remote_tick",
            entity = ?trigger.entity,
            remote_tick = trigger.remote.tick().get(),
            "packet carried remote timeline tick"
        );
        let Some(link) = estimator.estimate() else {
            trace!(
                target: "campfire_net_debug::sync",
                kind = "remote_estimate_waiting_for_latency_samples",
                remote_tick = trigger.remote.tick().get(),
                latency_samples = estimator.samples(),
                "remote timeline estimate skipped until latency samples are available"
            );
            return;
        };
        if let Some(RemoteCorrection::Stepped(by)) =
            timeline.update(trigger.remote, link, tick_rate.0)
        {
            debug!(
                target: "campfire_net_debug::sync",
                link = ?trigger.entity,
                ?by,
                estimate = ?timeline.estimate,
                "the remote timeline's estimate stepped"
            );
        }
    }

    /// Advances the estimate by the frame's real time: real time passes during a rollback too,
    /// so the advance never skips a frame.
    pub(crate) fn advance(
        clock: Res<'_, Clock>,
        tick_rate: Res<'_, TimelineRate>,
        mut query: Query<'_, '_, &mut Self, With<Linked>>,
    ) {
        let delta = TickSpan::from_duration(clock.delta(), tick_rate.0);
        for mut timeline in &mut query {
            timeline.estimate = timeline.estimate + delta;
        }
    }

    /// Reset the bool that tracks if we received a packet this frame
    pub(crate) fn reset_received_packet(mut query: Query<'_, '_, &mut Self, With<Linked>>) {
        for mut timeline in &mut query {
            timeline.received_packet = false;
        }
    }
}

/// The link's one-way latency, half its round trip, in ticks.
fn one_way(link: LinkEstimate, rate: TickRate) -> TickSpan {
    TickSpan::from_duration(link.rtt() / 2, rate)
}

/// The jitter at or below which the estimate's EMA gain is 1/10, which follows a change fast.
const LOW_JITTER: Duration = Duration::from_millis(1);
/// The jitter at or above which the gain is 1/50, which smooths the noise.
const HIGH_JITTER: Duration = Duration::from_millis(10);
/// The span between them, in nanoseconds.
const JITTER_SPAN_NANOS: u32 = 9_000_000;
/// The denominator of [`ema_gain`]: 50 · the span, as 1/10 is 5/50.
const EMA_GAIN_DENOMINATOR: NonZeroU32 = NonZeroU32::new(50 * JITTER_SPAN_NANOS).unwrap();

/// The numerator of the estimate's EMA gain at `jitter`, linear between the gains at
/// [`LOW_JITTER`] and [`HIGH_JITTER`]: with `p` the jitter past the low one, clamped to the span,
/// the gain is `1/10 · (span - p) / span + 1/50 · p / span = (5 · (span - p) + p) / (50 · span)`.
fn ema_gain(jitter: Duration) -> u32 {
    let past = jitter
        .saturating_sub(LOW_JITTER)
        .min(HIGH_JITTER - LOW_JITTER);
    let past = u32::try_from(past.as_nanos()).expect("the clamp keeps it under the span");
    5 * (JITTER_SPAN_NANOS - past) + past
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use campfire_net_core::TickInstant;

    use crate::remote_timeline::RemoteTimeline;

    impl RemoteTimeline {
        /// A timeline whose estimate of the remote's present is `estimate`, as after a first
        /// packet.
        pub fn at(estimate: TickInstant) -> Self {
            Self {
                estimate,
                last_received: Some(estimate),
                ..Self::default()
            }
        }

        /// [`Self::at`], in a frame that brought a packet.
        pub fn with_packet_at(estimate: TickInstant) -> Self {
            Self {
                received_packet: true,
                ..Self::at(estimate)
            }
        }
    }
}

#[cfg(test)]
mod tests;
