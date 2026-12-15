use std::time::Instant;

use bevy_ecs::resource::Resource;
use bevy_ecs::system::ResMut;
use campfire_vitals::{Histogram, HistogramSummary, SampleWindow};
use serde::{Deserialize, Serialize};

/// An app's frames: the time each took from the start of its `First` to its vitals' sample in
/// `Last`, by the OS's clock, as a frame's cost is real time whatever clock its app reads.
#[derive(Resource, Debug, Default)]
pub struct FrameVitals {
    started: Option<Instant>,
    work_ns: Histogram,
}

/// An app's frames in a window: how many ran and the time of their work, none if none ran.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameSection {
    pub work_ns: Option<HistogramSummary>,
}

impl FrameVitals {
    /// A frame starts, first in `First`.
    pub(crate) fn start(mut frame: ResMut<'_, Self>) {
        frame.started = Some(Instant::now());
    }

    /// The frame ends, in `Last`, before its vitals' sample.
    pub(crate) fn end(mut frame: ResMut<'_, Self>) {
        let started = frame.started.take().expect("a frame ends after it starts");
        frame.work_ns.record(Self::nanos(started.elapsed()));
    }

    pub fn take(&mut self, window: SampleWindow) -> FrameSection {
        FrameSection {
            work_ns: self.work_ns.take(window),
        }
    }

    fn nanos(elapsed: core::time::Duration) -> u64 {
        u64::try_from(elapsed.as_nanos()).unwrap_or(u64::MAX)
    }
}
