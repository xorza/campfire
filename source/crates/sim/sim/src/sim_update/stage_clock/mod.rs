use std::time::{Duration, Instant};

use bevy_ecs::resource::Resource;
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedule, SystemSet};
use bevy_ecs::system::ResMut;
use campfire_vitals::{Histogram, HistogramSummary, SampleWindow};
use serde::{Deserialize, Serialize};

use crate::sim_update::{SimEdgeSystems, SimSystems, begin_tick, end_tick};

/// The edges around the stages of a tick: before the first, between each two, after the last.
const EDGES: usize = SimSystems::ALL.len() + 1;

/// When the last tick passed each edge between its stages, as the probes of every sim schedule note
/// it, and each stage's time and the whole tick's in histograms, with the ticks each frame ran:
/// what each stage of a real tick costs, its `SimEdgeSystems::After` included. The tick's start and
/// end and `SimEdgeSystems::Start` fall outside every stage. It stays outside the sim's state, and
/// the probes touch nothing else, so a match plays as one without them (02-engine-core.md, The
/// stage clock ships).
#[derive(Resource, Debug)]
pub struct StageClock {
    /// When the last tick began.
    began: Instant,
    edges: [Instant; EDGES],
    stages_ns: [Histogram; SimSystems::ALL.len()],
    tick_ns: Histogram,
    /// The ticks of the frame running.
    frame_ticks: u64,
    ticks_per_frame: Histogram,
}

/// The clock's probes, which the sim's own systems hold, as the tick's start and end.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct StageClockSystems;

/// The sim's ticks in a window: each stage's time, the whole tick's, and the ticks each frame ran,
/// more than one where it caught up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClockSection {
    pub tick_ns: Option<HistogramSummary>,
    pub ticks_per_frame: Option<HistogramSummary>,
    pub inputs_ns: Option<HistogramSummary>,
    pub think_ns: Option<HistogramSummary>,
    pub act_ns: Option<HistogramSummary>,
    pub move_ns: Option<HistogramSummary>,
    pub collide_ns: Option<HistogramSummary>,
    pub hit_ns: Option<HistogramSummary>,
    pub resolve_ns: Option<HistogramSummary>,
    pub mode_ns: Option<HistogramSummary>,
    pub vision_ns: Option<HistogramSummary>,
}

impl Default for StageClock {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            began: now,
            edges: [now; EDGES],
            stages_ns: Default::default(),
            tick_ns: Histogram::default(),
            frame_ticks: 0,
            ticks_per_frame: Histogram::default(),
        }
    }
}

impl StageClock {
    /// How long `stage` took in the last tick.
    pub fn stage(&self, stage: SimSystems) -> Duration {
        let index = Self::index(stage);
        self.edges[index + 1].duration_since(self.edges[index])
    }

    /// Ends the frame running, which ran the ticks since the last.
    pub fn frame_ended(&mut self) {
        self.ticks_per_frame.record(self.frame_ticks);
        self.frame_ticks = 0;
    }

    /// The ticks in `window`.
    pub fn take(&mut self, window: SampleWindow) -> ClockSection {
        let [
            inputs,
            think,
            act,
            r#move,
            collide,
            hit,
            resolve,
            mode,
            vision,
        ] = self.stages_ns.each_mut().map(|stage| stage.take(window));
        ClockSection {
            tick_ns: self.tick_ns.take(window),
            ticks_per_frame: self.ticks_per_frame.take(window),
            inputs_ns: inputs,
            think_ns: think,
            act_ns: act,
            move_ns: r#move,
            collide_ns: collide,
            hit_ns: hit,
            resolve_ns: resolve,
            mode_ns: mode,
            vision_ns: vision,
        }
    }

    fn index(stage: SimSystems) -> usize {
        SimSystems::ALL
            .iter()
            .position(|&each| each == stage)
            .expect("a stage of the tick")
    }

    /// Adds to `schedule` a probe at the tick's start, before its random sequences, one at each
    /// edge, after the stage before it and its `SimEdgeSystems::After` and before the stage after
    /// it, and the last before the tick's end, which records the tick.
    pub(crate) fn add_probes(schedule: &mut Schedule) {
        let probe =
            |edge: usize| move |mut clock: ResMut<'_, Self>| clock.edges[edge] = Instant::now();
        schedule.add_systems(
            (
                (|mut clock: ResMut<'_, Self>| clock.began = Instant::now()).before(begin_tick),
                probe(0)
                    .after(SimEdgeSystems::Start)
                    .before(SimSystems::Inputs),
            )
                .in_set(StageClockSystems),
        );
        for (edge, stages) in SimSystems::ALL.windows(2).enumerate() {
            schedule.add_systems(
                probe(edge + 1)
                    .after(SimEdgeSystems::After(stages[0]))
                    .before(stages[1])
                    .in_set(StageClockSystems),
            );
        }
        schedule.add_systems(
            Self::record
                .after(SimEdgeSystems::After(SimSystems::Vision))
                .before(end_tick)
                .in_set(StageClockSystems),
        );
    }

    /// The last probe: the tick's last edge, and each stage's time and the tick's into their
    /// histograms.
    fn record(mut clock: ResMut<'_, Self>) {
        let clock = &mut *clock;
        let now = Instant::now();
        clock.edges[EDGES - 1] = now;
        for (stage, edges) in clock.stages_ns.iter_mut().zip(clock.edges.windows(2)) {
            stage.record(Self::nanos(edges[1].duration_since(edges[0])));
        }
        clock
            .tick_ns
            .record(Self::nanos(now.duration_since(clock.began)));
        clock.frame_ticks += 1;
    }

    fn nanos(time: Duration) -> u64 {
        u64::try_from(time.as_nanos()).unwrap_or(u64::MAX)
    }
}

#[cfg(test)]
mod tests;
