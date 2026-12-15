use serde::{Deserialize, Serialize};

use crate::sample_window::SampleWindow;

/// The most a value under a bound reached in each window, as a queue's bytes against its budget;
/// its owner holds the value, records each rise and gives the value it holds at each take, where
/// the window starts again (02-engine-core.md, A bound near its end is an event).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peak {
    bound: u64,
    peaks: [u64; 2],
}

/// The most a value reached in a window, and the bound it may not pass.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeakSummary {
    pub peak: u64,
    pub bound: u64,
}

impl Peak {
    /// A value of zero under `bound`.
    pub const fn new(bound: u64) -> Self {
        Self {
            bound,
            peaks: [0; 2],
        }
    }

    /// The value rose to `value`.
    pub const fn record(&mut self, value: u64) {
        let second = &mut self.peaks[SampleWindow::Second.index()];
        if value > *second {
            *second = value;
        }
    }

    /// The most the value reached in `window`, `now` at least, the value its owner holds, where
    /// the window starts again; the second's take folds its peak into the period's.
    pub const fn take(&mut self, window: SampleWindow, now: u64) -> PeakSummary {
        let held = self.peaks[window.index()];
        let peak = if now > held { now } else { held };
        if matches!(window, SampleWindow::Second) {
            let period = &mut self.peaks[SampleWindow::Period.index()];
            if peak > *period {
                *period = peak;
            }
        }
        self.peaks[window.index()] = now;
        PeakSummary {
            peak,
            bound: self.bound,
        }
    }
}

impl PeakSummary {
    /// Whether the peak passed three quarters of its bound.
    pub const fn is_near_bound(&self) -> bool {
        // In 128 bits, as 4 × a peak of `u64` would not fit.
        self.peak as u128 * 4 > self.bound as u128 * 3
    }
}

#[cfg(test)]
mod tests;
