use core::mem;
use core::time::Duration;

use bevy_app::{App, AppExit, First, Last};
use bevy_ecs::message::MessageReader;
use bevy_ecs::resource::Resource;
use bevy_ecs::schedule::{IntoScheduleConfigs, SystemSet};
use bevy_ecs::system::ResMut;
use campfire_codec::FlatFields;
use campfire_console::{VitalsAsk, VitalsTable};
use campfire_log::LogEvent;
use campfire_net_core::Instant;
use campfire_vitals::{ProcessReader, ProcessSection, SampleWindow};

use crate::vitals::frame_vitals::FrameVitals;
use crate::vitals::process_vitals_lost::ProcessVitalsLost;
use crate::vitals::vitals_period::VitalsPeriod;
use crate::vitals::vitals_ring::VitalsRing;
use crate::vitals::vitals_sample::VitalsSample;
use crate::vitals::vitals_sampled::VitalsSampled;

/// An app's sampler: at the first frame past each whole second of its frame clock it takes a sample
/// of its sections into the ring of the last minute, and at each period's end one of the period,
/// which the log takes, as at the frame its app exits, of the period so far; the process's own
/// vitals, when the app holds them (02-engine-core.md, One sample a second, a ring of a minute;
/// 02-engine-core.md, The last period at the exit).
#[derive(Resource, Debug)]
pub struct VitalsSampler<S> {
    ring: VitalsRing<S>,
    /// The sample each take fills, its buffers kept.
    scratch: S,
    process: Option<Box<dyn ProcessReader>>,
    period: VitalsPeriod,
    /// The second the next sample waits for, from the first frame.
    next: Option<Instant>,
    /// The seconds taken since the period's last sample.
    seconds: u32,
    exit: SamplerExit,
}

/// Where the sampler's app is in its exit: running, its exit asked in this frame, so its sample
/// takes the period so far, or that sample taken, after which it takes none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SamplerExit {
    Running,
    Due,
    Sampled,
}

/// The app's sample of its vitals, last in `Last`, which the app's own system of its sample joins,
/// after the frame's end.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VitalsSystems;

/// What a frame's sample takes: the second, or the second and then the period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SampleDue {
    Second,
    SecondAndPeriod,
}

impl<S: VitalsSample> VitalsSampler<S> {
    const SECOND: Duration = Duration::from_secs(1);

    /// A sampler of `period`, which holds no process's vitals until it is handed them.
    pub fn new(period: VitalsPeriod) -> Self {
        Self {
            ring: VitalsRing::new(),
            scratch: S::default(),
            process: None,
            period,
            next: None,
            seconds: 0,
            exit: SamplerExit::Running,
        }
    }

    /// Holds the process's vitals, which one app of the process holds, as their source reads
    /// them.
    pub fn hold(&mut self, process: Box<dyn ProcessReader>) {
        assert!(
            self.process.is_none(),
            "an app holds the process's vitals once"
        );
        self.process = Some(process);
    }

    /// Installs the sampler in `app`, with its frames' vitals and the set its sample joins.
    pub fn install(self, app: &mut App) {
        app.insert_resource(self);
        app.init_resource::<FrameVitals>();
        app.add_systems(First, FrameVitals::start);
        app.add_systems(
            Last,
            (FrameVitals::end, Self::note_exit).before(VitalsSystems),
        );
    }

    /// Marks the frame an exit was asked in, before its sample, which then takes the period so
    /// far: an exit asked after the frame's sample takes none.
    fn note_exit(mut sampler: ResMut<'_, Self>, mut exits: MessageReader<'_, '_, AppExit>) {
        if !exits.is_empty() {
            exits.clear();
            if sampler.exit == SamplerExit::Running {
                sampler.exit = SamplerExit::Due;
            }
        }
    }

    /// Takes the frame's sample, when one is due at `now`: the second's into the ring, and at a
    /// period's end the period's into the log, each filled in place by `fill` of its window and
    /// of the process's section, which the second's reads.
    pub fn sample(
        &mut self,
        now: Instant,
        mut fill: impl FnMut(&mut S, SampleWindow, Option<ProcessSection>),
    ) {
        let Some(due) = self.due(now) else {
            return;
        };
        let process = self.process(SampleWindow::Second);
        fill(&mut self.scratch, SampleWindow::Second, process);
        self.ring.push(&self.scratch);
        if due == SampleDue::SecondAndPeriod {
            let process = self.process(SampleWindow::Period);
            fill(&mut self.scratch, SampleWindow::Period, process);
            let sampled = VitalsSampled {
                sample: mem::take(&mut self.scratch),
            };
            sampled.log();
            self.scratch = sampled.sample;
        }
    }

    /// What the frame at `now` samples: none until a whole second passed since the last sample,
    /// or since the first frame; a frame late by more than a second still takes one sample, and
    /// the next waits for the next whole second after it. The frame of an exit takes the second
    /// and the period so far, and none after it.
    fn due(&mut self, now: Instant) -> Option<SampleDue> {
        match self.exit {
            SamplerExit::Running => {}
            SamplerExit::Due => {
                self.exit = SamplerExit::Sampled;
                self.seconds = 0;
                return Some(SampleDue::SecondAndPeriod);
            }
            SamplerExit::Sampled => return None,
        }
        let Some(next) = self.next else {
            self.next = Some(now + Self::SECOND);
            return None;
        };
        if now < next {
            return None;
        }
        let behind = (now - next).as_nanos() / Self::SECOND.as_nanos();
        let skipped = u32::try_from(behind + 1).expect("a stall under 136 years");
        self.next = Some(next + Self::SECOND * skipped);
        self.seconds += 1;
        if self.seconds < self.period.seconds().get() {
            return Some(SampleDue::Second);
        }
        self.seconds = 0;
        Some(SampleDue::SecondAndPeriod)
    }

    /// The process's section of `window`, when the app holds the process's vitals: the second's
    /// reads the OS first, which the period's then takes too. A read the OS refuses is logged,
    /// and the app holds the process's vitals no more.
    fn process(&mut self, window: SampleWindow) -> Option<ProcessSection> {
        let process = self.process.as_mut()?;
        if window == SampleWindow::Second && ProcessVitalsLost::report(process.read()).is_none() {
            self.process = None;
            return None;
        }
        Some(process.take(window))
    }

    /// The table of the ring's latest `ask.seconds` samples, as many as it holds.
    pub fn table(&self, ask: &VitalsAsk) -> VitalsTable {
        let held = self.ring.len();
        let asked = usize::try_from(ask.seconds.get()).expect("a u32 fits a usize");
        let samples: Vec<FlatFields> = (self.ring.iter())
            .skip(held.saturating_sub(asked))
            .map(|sample| FlatFields::of(sample).expect("a sample's sections flatten"))
            .collect();
        VitalsTable::new(&samples, u32::try_from(held).expect("a ring of a minute"))
    }

    pub const fn ring(&self) -> &VitalsRing<S> {
        &self.ring
    }
}

#[cfg(test)]
mod tests;
