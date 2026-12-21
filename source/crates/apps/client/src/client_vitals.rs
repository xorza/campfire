use bevy::app::{App, Last, PostUpdate};
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::resource_exists;
use bevy::ecs::system::{Local, Res, ResMut};
use campfire_console::{ConsoleAnswer, Reply};
use campfire_host::{
    FrameSection, FrameVitals, ReceiptWriter, ReceivedTick, VitalsPeriod, VitalsSample,
    VitalsSampler, VitalsSystems,
};
use campfire_net_prediction::{PredictionSection, PredictionVitals};
use campfire_net_sync::{LocalTimelineSync, TimelineSection};
use campfire_net_timeline::Clock;
use campfire_runner::{SimSection, SimVitals};
use campfire_session::{ClientConsole, NetSection, NetVitals, VitalsRequest};
use campfire_vitals::ProcessSection;
use serde::{Deserialize, Serialize};

use crate::window_vitals::{WindowSample, WindowSection};

/// A client's vitals in a window: its frames, its sim, its network, its input timeline, its
/// prediction, the receipts its writer skipped, its window's, none for a bot, and the process's,
/// which the client's process holds whether it runs a window or a bot
/// (02-engine-core.md, A section for each layer, composed by the app).
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientVitals {
    pub frame: FrameSection,
    pub sim: SimSection,
    pub net: NetSection,
    pub timeline: TimelineSection,
    pub prediction: PredictionSection,
    pub receipts_skipped: u64,
    pub window: Option<WindowSection>,
    pub process: Option<ProcessSection>,
}

/// Field by field, so the ring's slot a sample is cloned into keeps its buffers.
impl Clone for ClientVitals {
    fn clone(&self) -> Self {
        Self {
            frame: self.frame,
            sim: self.sim,
            net: self.net.clone(),
            timeline: self.timeline,
            prediction: self.prediction,
            receipts_skipped: self.receipts_skipped,
            window: self.window.clone(),
            process: self.process,
        }
    }

    fn clone_from(&mut self, source: &Self) {
        self.frame = source.frame;
        self.sim = source.sim;
        self.net.clone_from(&source.net);
        self.timeline = source.timeline;
        self.prediction = source.prediction;
        self.receipts_skipped = source.receipts_skipped;
        self.window.clone_from(&source.window);
        self.process = source.process;
    }
}

impl VitalsSample for ClientVitals {
    const MESSAGE: &'static str = "the client's vitals";
}

impl ClientVitals {
    /// Installs the client's sampler of `period` in `app`.
    pub(crate) fn install(app: &mut App, period: VitalsPeriod) {
        VitalsSampler::<Self>::new(period).install(app);
        app.add_systems(
            Last,
            (
                SimVitals::end_frame.before(VitalsSystems),
                Self::sample.in_set(VitalsSystems),
            ),
        );
        app.add_systems(
            PostUpdate,
            Self::answer.run_if(resource_exists::<ClientConsole>),
        );
    }

    /// Answers the requests of the client's vitals, each a table of its ring as it stands, after
    /// the last tick the client received.
    fn answer(
        mut console: ResMut<'_, ClientConsole>,
        (sampler, received): (Res<'_, VitalsSampler<Self>>, Res<'_, ReceivedTick>),
        mut asked: Local<'_, Vec<VitalsRequest>>,
    ) {
        console.take_vitals(&mut asked);
        let tick = (received.get()).and_then(|next| next.get().checked_sub(1));
        for request in asked.drain(..) {
            console.answer(Reply {
                id: request.id,
                tick,
                answer: ConsoleAnswer::Vitals(sampler.table(&request.ask)),
            });
        }
    }

    /// Takes the frame's sample when one is due.
    fn sample(
        clock: Res<'_, Clock>,
        mut sampler: ResMut<'_, VitalsSampler<Self>>,
        mut frame: ResMut<'_, FrameVitals>,
        (mut sim, mut net): (SimVitals<'_, '_>, NetVitals<'_, '_>),
        (mut timeline, mut prediction, mut receipts): (
            ResMut<'_, LocalTimelineSync>,
            ResMut<'_, PredictionVitals>,
            Option<ResMut<'_, ReceiptWriter>>,
        ),
        mut window_sample: WindowSample<'_>,
    ) {
        sampler.sample(clock.frame(), |sample, window, process| {
            sample.frame = frame.take(window);
            sample.sim = sim.take(window);
            net.take(window, &mut sample.net);
            sample.timeline = timeline.take_vitals(window);
            sample.prediction = prediction.take(window);
            sample.receipts_skipped = (receipts.as_mut()).map_or(0, |writer| {
                writer.bypass_change_detection().take_skipped(window)
            });
            window_sample.take(window, &mut sample.window);
            sample.process = process;
        });
    }
}
