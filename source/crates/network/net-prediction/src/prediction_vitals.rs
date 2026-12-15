use bevy_ecs::resource::Resource;
use campfire_vitals::{Counter, Histogram, HistogramSummary, SampleWindow};
use serde::{Deserialize, Serialize};

/// The client's rollbacks and the frames it held at its rollback window's edge
/// (11-net-stack/time.md, The client measures its timelines).
#[derive(Default, Resource, Debug)]
pub struct PredictionVitals {
    rollbacks: Counter,
    /// The ticks each rollback simulated again.
    depth: Histogram,
    rollback_ticks: Counter,
    held_frames: Counter,
}

/// The client's prediction in a window: each rollback's depth, whose count is the rollbacks, the
/// ticks they simulated again and the frames held.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PredictionSection {
    pub depth: Option<HistogramSummary>,
    pub rollback_ticks: u64,
    pub held_frames: u64,
}

impl PredictionVitals {
    /// A rollback simulated `ticks` again.
    pub(crate) fn rolled_back(&mut self, ticks: u32) {
        self.rollbacks.add(1);
        self.depth.record(u64::from(ticks));
        self.rollback_ticks.add(u64::from(ticks));
    }

    /// The timeline held a frame at the rollback window's edge.
    pub(crate) const fn held_frame(&mut self) {
        self.held_frames.add(1);
    }

    /// The rollbacks since the client started.
    pub const fn rollbacks(&self) -> u64 {
        self.rollbacks.total()
    }

    /// The ticks the rollbacks simulated again since the client started.
    pub const fn rollback_ticks(&self) -> u64 {
        self.rollback_ticks.total()
    }

    /// The frames held since the client started.
    pub const fn held_frames(&self) -> u64 {
        self.held_frames.total()
    }

    /// The prediction's vitals in `window`.
    pub fn take(&mut self, window: SampleWindow) -> PredictionSection {
        PredictionSection {
            depth: self.depth.take(window),
            rollback_ticks: self.rollback_ticks.take(window),
            held_frames: self.held_frames.take(window),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rollbacks of 3 and 5 ticks and a frame held: two depths of at most 5, 8 ticks again and a
    /// frame, which the next window holds none of and the totals keep.
    #[test]
    fn a_window_holds_its_rollbacks_and_the_totals_keep_them() {
        let mut vitals = PredictionVitals::default();
        vitals.rolled_back(3);
        vitals.rolled_back(5);
        vitals.held_frame();
        let section = vitals.take(SampleWindow::Second);
        let depth = section.depth.unwrap();
        assert_eq!((depth.count.get(), depth.max), (2, 5));
        assert_eq!((section.rollback_ticks, section.held_frames), (8, 1));
        assert_eq!(
            vitals.take(SampleWindow::Second),
            PredictionSection::default()
        );
        let totals = (
            vitals.rollbacks(),
            vitals.rollback_ticks(),
            vitals.held_frames(),
        );
        assert_eq!(totals, (2, 8, 1));
    }
}
