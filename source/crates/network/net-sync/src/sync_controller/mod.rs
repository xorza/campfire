use campfire_math::Rounding;
use campfire_net_core::TickSpan;

use crate::deficit::Deficit;
use crate::sync_adjustment::SyncAdjustment;
use crate::sync_setup::SyncSetup;

/// Keeps a timeline on its objective: a step to it at the first sample and past the largest
/// error, and a change of speed at an error that repeats on one side
/// (11-net-stack/time.md, Each timeline is a concrete struct that owns a `SyncController`).
#[derive(Debug)]
pub struct SyncController {
    /// How many errors in a row were on one side of the objective, past the band.
    consecutive_errors: u8,
    /// Whether the previous error was ahead of the objective, or on it.
    previous_error_ahead: bool,
    /// The speed of the timeline relative to the system clock.
    relative_speed: f32,
    /// Whether a sample came since the last reset.
    is_synced: bool,
}

impl Default for SyncController {
    fn default() -> Self {
        Self {
            consecutive_errors: 0,
            previous_error_ahead: true,
            relative_speed: 1.0,
            is_synced: false,
        }
    }
}

impl SyncController {
    /// What a sample whose timeline is `error` ticks past its objective, behind when negative,
    /// does to it, and the speed it runs at from then on. The first sample after a reset steps to
    /// the objective, whatever its error.
    pub fn correct(
        &mut self,
        setup: &SyncSetup,
        deficit: Deficit,
        error: TickSpan,
    ) -> SyncAdjustment {
        let adjustment = if self.is_synced {
            self.adjustment(setup, deficit, error)
        } else {
            SyncAdjustment::Resync
        };
        self.is_synced = true;
        self.relative_speed = match adjustment {
            SyncAdjustment::SpeedAdjust(ratio) => ratio,
            SyncAdjustment::Nominal | SyncAdjustment::Resync => 1.0,
        };
        adjustment
    }

    /// The speed of the timeline relative to the system clock: 1 until an error repeats.
    pub const fn relative_speed(&self) -> f32 {
        self.relative_speed
    }

    /// Whether a sample came since the last reset.
    pub const fn is_synced(&self) -> bool {
        self.is_synced
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// The adjustment for an error of `error` ticks. Any error behind the objective steps to it at
    /// once when `deficit` says so, as each input it sends meanwhile goes later, so its band lies
    /// ahead of its objective alone (11-net-stack/time.md, A client behind steps, a client ahead
    /// slews; 11-net-stack/time.md, The input timeline's band lies ahead of its objective). Any
    /// other error past the band adjusts the speed only once it repeats on one side of the
    /// objective: a sign flip starts a new run, since errors on both sides are noise, not drift.
    fn adjustment(
        &mut self,
        setup: &SyncSetup,
        deficit: Deficit,
        error: TickSpan,
    ) -> SyncAdjustment {
        let margins = setup.margins();
        let ahead = !error.is_negative();
        let flipped = ahead != self.previous_error_ahead;
        self.previous_error_ahead = ahead;
        let size = error.unsigned_abs();
        if size > margins.max_error_margin || (!ahead && deficit == Deficit::Step) {
            self.consecutive_errors = 0;
            return SyncAdjustment::Resync;
        }
        if size <= margins.error_margin {
            self.consecutive_errors = 0;
            return SyncAdjustment::Nominal;
        }
        self.consecutive_errors = if flipped {
            1
        } else {
            self.consecutive_errors.saturating_add(1)
        };
        if self.consecutive_errors < setup.consecutive_errors_threshold() {
            return SyncAdjustment::Nominal;
        }
        // At most 1, so its 24 bits fit an `f32` exactly, and the band's bounds keep the divisor
        // above 0.
        let error_ratio = size
            .value()
            .checked_div(margins.max_error_margin.value(), Rounding::NearestEven)
            .expect("the band keeps the largest error above 0");
        #[expect(
            clippy::cast_precision_loss,
            reason = "a ratio of at most 1 has 24 bits"
        )]
        let error_ratio = error_ratio.to_bits() as f32 / 16_777_216.0;
        // Above 1 and finite, as the setup's factor is.
        let adjustment = 1.0 + (setup.speedup_factor() - 1.0) * error_ratio * 2.0;
        SyncAdjustment::SpeedAdjust(if ahead { 1.0 / adjustment } else { adjustment })
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::sync_controller::SyncController;

    impl SyncController {
        /// A controller whose first sample came, at the nominal speed.
        pub fn synced() -> Self {
            Self {
                is_synced: true,
                ..Self::default()
            }
        }
    }
}

#[cfg(test)]
mod tests;
