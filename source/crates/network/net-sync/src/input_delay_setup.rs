use core::time::Duration;

use bevy_reflect::Reflect;
use campfire_math::TickRate;
use campfire_net_core::TickSpan;

use crate::link_timing::LinkTiming;
use crate::sync_setup::SyncSetup;

/// How far a client delays its inputs, and how far it predicts, each in ticks.
#[derive(Debug, Clone, Copy, Reflect)]
pub struct InputDelaySetup {
    /// The fewest ticks of input delay, whatever the latency: 0 for the most responsive game; more
    /// for a game that keeps one feel as the latency changes.
    min_input_delay_ticks: u16,
    /// The most ticks of input delay that cover the latency before prediction covers the rest:
    /// delay avoids rollbacks at low latency, and costs responsiveness.
    max_input_delay_before_prediction: u16,
    /// The client's rollback window: the most ticks it predicts past the newest tick of its
    /// server's packets, which no rollback restores past and its prediction holds at; more delay
    /// covers any latency past it (11-net-stack/time.md, A client predicts no further than its
    /// rollback window).
    max_predicted_ticks: u16,
}

impl InputDelaySetup {
    /// The ticks the input timeline's lead keeps past the link's latency and its jitter margin,
    /// for an input to reach the server before the server reads its tick
    /// (11-net-stack/time.md, An input leads by one margin for each reason).
    pub(crate) const LEAD_PIPELINE_TICKS: i32 = 2;

    pub const fn min_input_delay_ticks(&self) -> u16 {
        self.min_input_delay_ticks
    }

    pub const fn max_input_delay_before_prediction(&self) -> u16 {
        self.max_input_delay_before_prediction
    }

    pub const fn max_predicted_ticks(&self) -> u16 {
        self.max_predicted_ticks
    }

    /// No input delay while the prediction its latency calls for stays within a window of 20
    /// ticks.
    pub const fn no_input_delay() -> Self {
        Self {
            min_input_delay_ticks: 0,
            max_input_delay_before_prediction: 0,
            max_predicted_ticks: 20,
        }
    }

    /// Compute the amount of input delay that should be applied, considering the link's
    /// estimate; with none yet, an RTT and a jitter of zero. However the bounds of delay fall,
    /// the delay keeps the client's prediction within its window, the newest server packet's tick
    /// being at most a heartbeat old while the server runs: the round trip, the jitter margin,
    /// the lead's pipeline ticks, the band it runs ahead of its objective within and the
    /// heartbeat's ticks, less the delay (11-net-stack/time.md, A client predicts no further than
    /// its rollback window).
    pub(crate) fn input_delay_ticks(
        self,
        link: LinkTiming,
        sync_setup: &SyncSetup,
        tick_rate: TickRate,
    ) -> u16 {
        let (rtt, jitter) = link
            .estimate
            .map_or((Duration::ZERO, Duration::ZERO), |estimate| {
                (estimate.rtt(), estimate.jitter())
            });
        let covered = TickSpan::from_duration(rtt, tick_rate)
            + sync_setup.jitter_margin_span(jitter, tick_rate);
        let rtt_ticks = u16::try_from(covered.to_i32_ceil()).unwrap_or(u16::MAX);
        let band = TickSpan::try_from(sync_setup.margins().error_margin)
            .expect("a sync margin fits a span");
        let predicted = covered
            + TickSpan::from(Self::LEAD_PIPELINE_TICKS)
            + band
            + TickSpan::from_duration(link.heartbeat, tick_rate);
        let predicted_ticks = u16::try_from(predicted.to_i32_ceil()).unwrap_or(u16::MAX);
        self.bounded_delay_ticks(rtt_ticks)
            .max(predicted_ticks.saturating_sub(self.max_predicted_ticks))
    }

    /// The delay the bounds give a latency of `rtt_ticks`.
    const fn bounded_delay_ticks(self, rtt_ticks: u16) -> u16 {
        // If the rtt is lower than the minimum input delay, we will apply the minimum input delay.
        if rtt_ticks <= self.min_input_delay_ticks {
            return self.min_input_delay_ticks;
        }
        // else, apply input delay up to the maximum input delay
        if rtt_ticks <= self.max_input_delay_before_prediction {
            return rtt_ticks;
        }
        // else, apply input delay up to the maximum input delay, and cover the rest with prediction
        // if not possible, add even more input delay
        if rtt_ticks
            <= self
                .max_predicted_ticks
                .saturating_add(self.max_input_delay_before_prediction)
        {
            self.max_input_delay_before_prediction
        } else {
            rtt_ticks - self.max_predicted_ticks
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::input_delay_setup::InputDelaySetup;

    impl InputDelaySetup {
        /// The setup of these bounds, each in ticks.
        ///
        /// # Panics
        ///
        /// When the minimum input delay exceeds the maximum before prediction.
        pub const fn new(
            min_input_delay_ticks: u16,
            max_input_delay_before_prediction: u16,
            max_predicted_ticks: u16,
        ) -> Self {
            assert!(
                min_input_delay_ticks <= max_input_delay_before_prediction,
                "the minimum input delay exceeds the maximum before prediction"
            );
            Self {
                min_input_delay_ticks,
                max_input_delay_before_prediction,
                max_predicted_ticks,
            }
        }

        /// Delay that covers up to 3 ticks of latency, then prediction for up to 7 more.
        pub const fn balanced() -> Self {
            Self {
                min_input_delay_ticks: 0,
                max_input_delay_before_prediction: 3,
                max_predicted_ticks: 7,
            }
        }

        /// A delay of `delay_ticks` ticks while the prediction its latency calls for stays within a
        /// window of 20 ticks.
        pub const fn fixed_input_delay(delay_ticks: u16) -> Self {
            Self {
                min_input_delay_ticks: delay_ticks,
                max_input_delay_before_prediction: delay_ticks,
                max_predicted_ticks: 20,
            }
        }
    }
}
