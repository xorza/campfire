use core::time::Duration;

use bevy_reflect::Reflect;
use campfire_math::TickRate;
use campfire_net_core::{PositiveTickSpan, TickSpan};

/// The margins a sync controller keeps about its objective, each in ticks but the jitter's
/// multiple.
#[derive(Clone, Copy, Debug, Reflect)]
pub struct SyncMargins {
    /// How many jitters the delay margin takes: the margin a packet's delivery time takes is
    /// `RTT / 2 + jitter * jitter_multiple + jitter_margin`.
    ///
    /// The jitter is half the smoothed mean absolute deviation of the RTT, not its standard
    /// deviation, and the delay's distribution is not known, so no multiple promises a share of
    /// packets. For a normal RTT, the mean absolute deviation is `σ·√(2/π) ≈ 0.80 σ`, so one
    /// jitter is about `0.40 σ` of the RTT.
    pub jitter_multiple: u8,
    /// A tail margin on top of the jitter-derived one: room for the delays that the jitter term
    /// misses.
    ///
    /// The default is 1 tick, which interpolation keeps. The input timeline defaults it to 0,
    /// since its objective adds a tick for the input to reach the server before its tick.
    pub jitter_margin: PositiveTickSpan,
    /// The error inside which the controlled timeline runs at the nominal speed: on both sides of
    /// its objective, or ahead of it alone for a timeline that steps a deficit.
    pub error_margin: PositiveTickSpan,
    /// The error past which the controlled timeline snaps to its objective.
    pub max_error_margin: PositiveTickSpan,
}

impl Default for SyncMargins {
    fn default() -> Self {
        Self {
            jitter_multiple: 4,
            jitter_margin: PositiveTickSpan::from_ticks(1),
            error_margin: PositiveTickSpan::from_ticks(1),
            max_error_margin: PositiveTickSpan::from_ticks(10),
        }
    }
}

/// The settings of a `SyncController`, which the local timeline's sync and the interpolation
/// timeline each keep their own of.
#[derive(Clone, Copy, Debug, Reflect)]
pub struct SyncSetup {
    margins: SyncMargins,
    /// How many errors in a row on one side of the objective start a change of speed.
    consecutive_errors_threshold: u8,
    /// The speed of a timeline half its largest error behind its objective, and twice as far
    /// from 1 at the largest error.
    speedup_factor: f32,
}

impl SyncSetup {
    /// # Panics
    ///
    /// Unless `speedup_factor` is finite and above 1, which keeps every speed the controller
    /// gives finite and above 0, and `error_margin` is at most `max_error_margin`.
    pub fn new(
        margins: SyncMargins,
        consecutive_errors_threshold: u8,
        speedup_factor: f32,
    ) -> Self {
        assert!(
            speedup_factor.is_finite(),
            "the speedup factor is not finite"
        );
        assert!(speedup_factor > 1.0, "the speedup factor is not above 1");
        assert!(
            margins.error_margin <= margins.max_error_margin,
            "the error margin is past the largest error"
        );
        Self {
            margins,
            consecutive_errors_threshold,
            speedup_factor,
        }
    }

    pub const fn margins(&self) -> SyncMargins {
        self.margins
    }

    pub(crate) const fn consecutive_errors_threshold(&self) -> u8 {
        self.consecutive_errors_threshold
    }

    pub(crate) const fn speedup_factor(&self) -> f32 {
        self.speedup_factor
    }

    /// The margin a link of this `jitter` takes, in ticks: [`SyncMargins::jitter_multiple`]
    /// jitters and [`SyncMargins::jitter_margin`], saturated at the largest span.
    pub fn jitter_margin_span(&self, jitter: Duration, rate: TickRate) -> TickSpan {
        let tail = TickSpan::try_from(self.margins.jitter_margin).unwrap_or(TickSpan::MAX);
        TickSpan::from_duration(jitter * u32::from(self.margins.jitter_multiple), rate) + tail
    }
}

impl From<SyncMargins> for SyncSetup {
    /// These margins, with a speed change after 3 errors in a row and a factor of 1.05.
    fn from(margins: SyncMargins) -> Self {
        Self::new(margins, 3, 1.05)
    }
}

impl Default for SyncSetup {
    fn default() -> Self {
        Self::from(SyncMargins::default())
    }
}

#[cfg(test)]
mod tests;
