use bevy_ecs::prelude::*;
use campfire_math::TickRate;
use campfire_net_connection::NetworkTopology;
use campfire_net_connection::NetworkingState;
use campfire_net_core::TickInstant;
use campfire_net_core::TickSpan;
use campfire_net_timeline::TimelineRate;
use campfire_net_transport::Transport;
use campfire_vitals::SampleWindow;
use tracing::trace;

use crate::deficit::Deficit;
use crate::input_delay_setup::InputDelaySetup;
use crate::input_timeline_setup::InputTimelineSetup;
use crate::link_estimate::LinkEstimate;
use crate::link_estimator::LinkEstimator;
use crate::link_timing::LinkTiming;
use crate::sync_adjustment::SyncAdjustment;
use crate::sync_controller::SyncController;
use crate::sync_setup::SyncSetup;
use crate::timeline_vitals::{TimelineCorrection, TimelineSection, TimelineVitals};

/// Runtime state for synchronizing the application-global
/// [`LocalTimeline`](campfire_net_timeline::LocalTimeline).
///
/// This resource is not a clock. The authoritative fractional simulation instant is constructed
/// from `LocalTimeline` and `Time<Fixed>` when synchronization runs.
#[derive(Resource, Debug, Default)]
pub struct LocalTimelineSync {
    controller: SyncController,
    /// Current input_delay_ticks that are being applied
    input_delay_ticks: u16,
    /// The input delay the link's latency calls for, which the next resync applies: a delay
    /// changes only with the timeline shift a resync makes, as inputs are stamped by it.
    link_input_delay_ticks: u16,
    pub(crate) vitals: TimelineVitals,
}

impl LocalTimelineSync {
    /// The input delay, in ticks.
    pub const fn input_delay(&self) -> u16 {
        self.input_delay_ticks
    }

    /// Whether the local timeline took its first sync since the link connected.
    pub const fn is_synced(&self) -> bool {
        self.controller.is_synced()
    }

    /// The speed the local timeline runs at, relative to the system clock.
    pub const fn relative_speed(&self) -> f32 {
        self.controller.relative_speed()
    }

    /// The timeline's vitals in `window`.
    pub fn take_vitals(&mut self, window: SampleWindow) -> TimelineSection {
        self.vitals.take(window)
    }

    /// How the last sync corrected the timeline: a step when it shifted it, a slew while it runs
    /// at another speed.
    pub(crate) fn correction(&self, shifted: bool) -> TimelineCorrection {
        if shifted {
            TimelineCorrection::Step
        } else if self.relative_speed() == 1.0 {
            TimelineCorrection::None
        } else {
            TimelineCorrection::Slew
        }
    }

    /// How far ahead of the remote's present the local timeline runs: far enough for its inputs
    /// to arrive, with the link's latency and its jitter margin, less the input delay, which
    /// assigns inputs to later ticks without advancing the clock.
    pub(crate) fn lead(
        &self,
        setup: &InputTimelineSetup,
        link: LinkEstimate,
        rate: TickRate,
    ) -> TickSpan {
        let network_delay = TickSpan::from_duration(link.rtt() / 2, rate);
        let jitter_margin = setup.sync.jitter_margin_span(link.jitter(), rate);
        let input_delay = TickSpan::from(i32::from(self.input_delay_ticks));
        // Inputs received by the server in `PreUpdate` are first read in
        // `FixedPreUpdate`, after `LocalTimeline` advances in `FixedFirst`.
        // Therefore an input packet that arrives while the server is at tick T
        // must contain inputs for at least tick T + 1; one tick more keeps it in
        // time through a stall that wakes every process together, which takes the
        // phase to the server's next tick away (11-net-stack/time.md, An input
        // leads by one margin for each reason).
        network_delay + jitter_margin + TickSpan::from(InputDelaySetup::LEAD_PIPELINE_TICKS)
            - input_delay
    }

    /// Takes a sample of the local timeline at `now` against its `objective`, and returns the
    /// whole ticks to shift it by when the sample steps it. A timeline behind sends late inputs,
    /// which the server applies late or drops, so it steps; one ahead costs only latency, so it
    /// slews. A step applies the link's input delay with the shift, in one: the objective
    /// subtracts the applied delay, so the new one moves it by their difference.
    pub(crate) fn sync(
        &mut self,
        setup: &SyncSetup,
        now: TickInstant,
        objective: TickInstant,
    ) -> Option<i32> {
        let adjustment = self
            .controller
            .correct(setup, Deficit::Step, now - objective);
        trace!(?now, ?objective, ?adjustment, "local timeline sync sample");
        if adjustment != SyncAdjustment::Resync {
            return None;
        }
        let objective = objective
            + TickSpan::from(
                i32::from(self.input_delay_ticks) - i32::from(self.link_input_delay_ticks),
            );
        self.input_delay_ticks = self.link_input_delay_ticks;
        // Up, so the timeline lands at its objective or ahead of it, inside its band
        // (11-net-stack/time.md, The input timeline's band lies ahead of its objective).
        Some((objective - now).to_i32_ceil())
    }

    /// Resets the controller and the link's input delay, which the first resync sets; the vitals
    /// go on.
    pub(crate) fn reset(&mut self) {
        trace!("Resetting LocalTimelineSync");
        let vitals = core::mem::take(&mut self.vitals);
        *self = Self {
            vitals,
            ..Self::default()
        };
    }
}

impl LocalTimelineSync {
    /// Recompute the global input delay from the client Link of the current topology, and
    /// apply it at once.
    ///
    /// Returns `false` when the topology has no client Link.
    pub(crate) fn recompute_input_delay(
        &mut self,
        setup: &InputTimelineSetup,
        topology: &NetworkTopology,
        links: &Query<'_, '_, (&LinkEstimator, &Transport)>,
        tick_rate: TickRate,
    ) -> bool {
        let client = match topology {
            NetworkTopology::Client(client) => *client,
            NetworkTopology::Undefined
            | NetworkTopology::Server(_)
            | NetworkTopology::Invalid(_) => return false,
        };
        let Ok((estimator, transport)) = links.get(client) else {
            return false;
        };
        // At once, where no resync will.
        let link = LinkTiming {
            estimate: estimator.estimate(),
            heartbeat: transport.heartbeat(),
        };
        self.set_link_input_delay(setup, link, tick_rate);
        self.input_delay_ticks = self.link_input_delay_ticks;
        true
    }

    /// Recompute input delay when the global configuration resource is inserted or replaced.
    pub(crate) fn recompute_input_delay_on_setup_update(
        _trigger: On<'_, '_, Insert<InputTimelineSetup>>,
        tick_rate: Res<'_, TimelineRate>,
        networking: Res<'_, NetworkingState>,
        links: Query<'_, '_, (&LinkEstimator, &Transport)>,
        setup: Res<'_, InputTimelineSetup>,
        mut timeline: ResMut<'_, Self>,
    ) {
        if !timeline.recompute_input_delay(&setup, &networking.topology, &links, tick_rate.0) {
            // Configuration is commonly installed before a Client connects. The
            // configured minimum is topology-independent; the first resync replaces it with the
            // latency-aware delay once the Link is ready.
            timeline.input_delay_ticks = setup.input_delay_setup.min_input_delay_ticks();
        }
        trace!(
            input_delay_ticks = timeline.input_delay(),
            setup = ?setup.input_delay_setup,
            topology = ?networking.topology,
            "recomputed global input delay after config update"
        );
    }

    /// Records the input delay the `link` calls for, which the next resync applies.
    pub(crate) fn set_link_input_delay(
        &mut self,
        setup: &InputTimelineSetup,
        link: LinkTiming,
        tick_rate: TickRate,
    ) {
        self.link_input_delay_ticks =
            setup
                .input_delay_setup
                .input_delay_ticks(link, &setup.sync, tick_rate);
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::local_timeline_sync::LocalTimelineSync;
    use crate::sync_controller::SyncController;
    use crate::timeline_vitals::TimelineVitals;

    impl LocalTimelineSync {
        /// A sync that took its first sample, with this input delay.
        pub fn synced(input_delay_ticks: u16) -> Self {
            Self {
                controller: SyncController::synced(),
                input_delay_ticks,
                link_input_delay_ticks: input_delay_ticks,
                vitals: TimelineVitals::default(),
            }
        }
    }
}

#[cfg(test)]
mod tests;
