use std::time::Instant;

use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use bevy::render::MainWorld;

use crate::window_vitals::WindowVitals;

/// The render app's clock, in its world: the time of each run of its `Render` schedule, from before
/// its first set to after its last, which the next extraction hands to the main world's
/// `WindowVitals`, as the render may run on a thread of its own (02-engine-core.md, The frame's
/// time, worst first).
#[derive(Resource, Debug, Default)]
pub(crate) struct RenderClock {
    began: Option<Instant>,
    /// The last run's time, not handed over yet.
    took_ns: Option<u64>,
}

impl RenderClock {
    /// A run begins, before `RenderSystems::ExtractCommands`.
    pub(crate) fn begin(mut clock: ResMut<'_, Self>) {
        clock.began = Some(Instant::now());
    }

    /// The run ends, after `RenderSystems::PostCleanup`.
    pub(crate) fn end(mut clock: ResMut<'_, Self>) {
        let began = clock.began.take().expect("a render ends after it begins");
        let took = u64::try_from(began.elapsed().as_nanos()).unwrap_or(u64::MAX);
        clock.took_ns = Some(took);
    }

    /// Hands the last run's time to the main world, in `ExtractSchedule`.
    pub(crate) fn hand_over(mut clock: ResMut<'_, Self>, mut main: ResMut<'_, MainWorld>) {
        if let Some(took) = clock.took_ns.take()
            && let Some(mut vitals) = main.get_resource_mut::<WindowVitals>()
        {
            vitals.render_ns.record(took);
        }
    }
}
