use campfire_math::TickRate;
use campfire_net_core::TickSpan;
use campfire_vitals::{Counter, Histogram, HistogramSummary, SampleWindow};
use serde::{Deserialize, Serialize};

/// The client's input timeline as its syncs found it: its lead over the server's present, as its
/// remote timeline estimates it, its error from its objective, and the steps and slews that
/// corrected it (11-net-stack/time.md, The client measures its timelines).
#[derive(Debug, Default)]
pub(crate) struct TimelineVitals {
    /// The lead's time, a timeline behind the server's present at none.
    lead_ns: Histogram,
    /// The error's time, either side of the objective.
    error_ns: Histogram,
    steps: Counter,
    slews: Counter,
}

/// What one sync of the input timeline found and did.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TimelineSample {
    /// The timeline's lead over the server's estimated present.
    pub(crate) lead: TickSpan,
    /// The timeline's distance past its objective, behind when negative.
    pub(crate) error: TickSpan,
    pub(crate) correction: TimelineCorrection,
}

/// How a sync corrected the timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TimelineCorrection {
    None,
    /// It stepped to its objective.
    Step,
    /// It runs at another speed than the system clock's.
    Slew,
}

/// The input timeline in a window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineSection {
    pub lead_ns: Option<HistogramSummary>,
    pub error_ns: Option<HistogramSummary>,
    pub steps: u64,
    pub slews: u64,
}

impl TimelineVitals {
    /// Records `sample`, its spans in time at `rate`.
    pub(crate) fn record(&mut self, sample: TimelineSample, rate: TickRate) {
        let nanos = |span: TickSpan| {
            u64::try_from(span.unsigned_abs().to_duration(rate).as_nanos()).unwrap_or(u64::MAX)
        };
        let lead = if sample.lead.is_negative() {
            0
        } else {
            nanos(sample.lead)
        };
        self.lead_ns.record(lead);
        self.error_ns.record(nanos(sample.error));
        match sample.correction {
            TimelineCorrection::None => {}
            TimelineCorrection::Step => self.steps.add(1),
            TimelineCorrection::Slew => self.slews.add(1),
        }
    }

    pub(crate) fn take(&mut self, window: SampleWindow) -> TimelineSection {
        TimelineSection {
            lead_ns: self.lead_ns.take(window),
            error_ns: self.error_ns.take(window),
            steps: self.steps.take(window),
            slews: self.slews.take(window),
        }
    }
}
