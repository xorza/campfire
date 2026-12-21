use bevy_ecs::resource::Resource;
use campfire_common::Tick;
use campfire_vitals::{Histogram, HistogramSummary, SampleWindow};
use serde::{Deserialize, Serialize};

/// Each input's slack as the server logs it, the ticks from the next tick to its stamp, and how
/// late each that took effect after its stamp was (11-net-stack/time.md, The server measures each
/// input's slack).
#[derive(Resource, Debug, Default)]
pub(crate) struct InputVitals {
    slack_ticks: Histogram,
    late_ticks: Histogram,
}

/// The server's inputs in a window: the slack of each in time, and the ticks each late one was
/// late by, whose count is the late inputs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputSection {
    pub slack_ticks: Option<HistogramSummary>,
    pub late_ticks: Option<HistogramSummary>,
}

impl InputVitals {
    /// An input stamped for `stamp` took effect in `tick`, logged as the server's next tick was
    /// `next`.
    pub(crate) fn logged(&mut self, stamp: Tick, tick: Tick, next: Tick) {
        debug_assert!(tick >= next, "an input takes effect from the next tick");
        if tick > stamp {
            self.late_ticks.record(tick.get() - stamp.get());
        } else {
            self.slack_ticks.record(stamp.get() - next.get());
        }
    }

    pub(crate) fn take(&mut self, window: SampleWindow) -> InputSection {
        InputSection {
            slack_ticks: self.slack_ticks.take(window),
            late_ticks: self.late_ticks.take(window),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Logged as tick 10 is next: inputs stamped 12 and 10 take effect there, 2 and 0 ticks of
    /// slack, and one stamped 8 takes effect in 10, 2 ticks late.
    #[test]
    fn an_input_counts_its_slack_or_its_lateness() {
        let mut vitals = InputVitals::default();
        let [next, early, on_time, late] = [10, 12, 10, 8].map(Tick::new);
        vitals.logged(early, early, next);
        vitals.logged(on_time, on_time, next);
        vitals.logged(late, next, next);
        let section = vitals.take(SampleWindow::Second);
        let (slack, late) = (section.slack_ticks.unwrap(), section.late_ticks.unwrap());
        assert_eq!((slack.count.get(), slack.max), (2, 2));
        assert_eq!((late.count.get(), late.max), (1, 2));
    }
}
