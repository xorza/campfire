use bevy_app::{App, Last, Plugin};
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_ecs::system::{Res, ResMut};
use campfire_host::{
    Checkpoints, FrameSection, FrameVitals, JournalWatch, VitalsPeriod, VitalsSample,
    VitalsSampler, VitalsSystems,
};
use campfire_net_timeline::Clock;
use campfire_runner::{SimSection, SimVitals};
use campfire_store::AppendSection;
use campfire_vitals::ProcessSection;
use serde::{Deserialize, Serialize};

use crate::net_vitals::{NetSection, NetVitals};
use crate::sim_server::input_vitals::{InputSection, InputVitals};

/// A server's vitals in a window: its frames, its sim, its network, its players' inputs, its
/// session's journal and the deltas its checkpoint thread held back once its match keeps them, and
/// the process's when the server is a process of its own (02-engine-core.md, A section for each
/// layer, composed by the app).
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerVitals {
    pub frame: FrameSection,
    pub sim: SimSection,
    pub net: NetSection,
    pub inputs: InputSection,
    pub journal: Option<AppendSection>,
    pub checkpoints_held_back: Option<u64>,
    pub process: Option<ProcessSection>,
}

/// Field by field, so the ring's slot a sample is cloned into keeps its buffers.
impl Clone for ServerVitals {
    fn clone(&self) -> Self {
        Self {
            frame: self.frame,
            sim: self.sim,
            net: self.net.clone(),
            inputs: self.inputs,
            journal: self.journal,
            checkpoints_held_back: self.checkpoints_held_back,
            process: self.process,
        }
    }

    fn clone_from(&mut self, source: &Self) {
        self.frame = source.frame;
        self.sim = source.sim;
        self.net.clone_from(&source.net);
        self.inputs = source.inputs;
        self.journal = source.journal;
        self.checkpoints_held_back = source.checkpoints_held_back;
        self.process = source.process;
    }
}

impl VitalsSample for ServerVitals {
    const MESSAGE: &'static str = "the server's vitals";
}

/// A server's sampler of its vitals, which holds the process's once a dedicated server hands them.
#[derive(Debug)]
pub(crate) struct ServerVitalsPlugin;

impl Plugin for ServerVitalsPlugin {
    fn build(&self, app: &mut App) {
        VitalsSampler::<ServerVitals>::new(VitalsPeriod::of_env()).install(app);
        app.init_resource::<InputVitals>();
        app.add_systems(
            Last,
            (
                SimVitals::end_frame.before(VitalsSystems),
                ServerVitals::sample.in_set(VitalsSystems),
            ),
        );
    }
}

impl ServerVitals {
    /// Takes the frame's sample when one is due.
    fn sample(
        clock: Res<'_, Clock>,
        mut sampler: ResMut<'_, VitalsSampler<Self>>,
        mut frame: ResMut<'_, FrameVitals>,
        (mut sim, mut net): (SimVitals<'_, '_>, NetVitals<'_, '_>),
        mut inputs: ResMut<'_, InputVitals>,
        (journal, mut checkpoints): (
            Option<Res<'_, JournalWatch>>,
            Option<ResMut<'_, Checkpoints>>,
        ),
    ) {
        sampler.sample(clock.frame(), |sample, window, process| {
            sample.frame = frame.take(window);
            sample.sim = sim.take(window);
            net.take(window, &mut sample.net);
            sample.inputs = inputs.take(window);
            sample.journal = (journal.as_deref()).map(|journal| journal.take_vitals(window));
            sample.checkpoints_held_back = (checkpoints.as_mut())
                .map(|checkpoints| checkpoints.bypass_change_detection().take_held_back(window));
            sample.process = process;
        });
    }
}
