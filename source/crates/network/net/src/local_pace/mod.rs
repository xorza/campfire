use std::sync::Arc;
use std::time::Duration;

use bevy_app::{App, First, Plugin};
use bevy_ecs::resource::Resource;
use bevy_ecs::schedule::{IntoScheduleConfigs, SystemSet};
use bevy_ecs::world::World;
use bevy_time::{Time, TimeSystems, Virtual};
use campfire_host::Pace;
use campfire_math::TickRate;
use campfire_net_timeline::SetTickRate;
use campfire_sim::SimTick;

/// Applies a local match's pause to an app's clock, its client's or its local server's, at the
/// start of each frame, before the frame's time advances: a pause stops `Time<Virtual>`, so no
/// fixed tick runs. Its rate is its server's, which the client follows as any client does
/// (08-sessions.md, The pace sets the tick rate).
#[derive(Debug)]
pub struct LocalPacePlugin {
    pub pace: Arc<Pace>,
}

/// The pace's application to the app's clock in `First`, which a system that holds the pace goes
/// before.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct PaceSystems;

/// The pace an app follows, and the pause it applied last.
#[derive(Resource, Debug)]
struct Paced {
    pace: Arc<Pace>,
    paused: bool,
}

/// The most time a frame advances its clock by at `rate`: `SimTick::FRAME_MOST` ticks. The one
/// source of `Time<Virtual>::max_delta`, on the server and the client, at every speed.
pub(crate) fn frame_most(rate: TickRate) -> Duration {
    let ticks = u32::try_from(SimTick::FRAME_MOST.get()).expect("a frame's ticks fit a u32");
    rate.period() * ticks
}

/// The rate an app's clock runs its timelines at, a server's or a client's.
#[derive(Debug)]
pub(crate) struct ClockRate;

impl ClockRate {
    /// Runs the timelines of `world`'s app at `rate`, which the stack's `SetTickRate` gives
    /// `Time<Fixed>` and the timelines while the sim keeps the session's, and bounds a frame's
    /// time to `frame_most` of it, so a frame runs as many ticks at most at every rate.
    pub(crate) fn set(world: &mut World, rate: TickRate) {
        world.trigger(SetTickRate(rate));
        world
            .resource_mut::<Time<Virtual>>()
            .set_max_delta(frame_most(rate));
    }
}

impl Plugin for LocalPacePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Paced {
            pace: Arc::clone(&self.pace),
            paused: false,
        });
        app.add_systems(First, Paced::apply.in_set(PaceSystems).before(TimeSystems));
    }
}

impl Paced {
    fn apply(world: &mut World) {
        let paced = world.resource::<Self>();
        let paused = paced.pace.is_paused();
        if paused == paced.paused {
            return;
        }
        let mut time = world.resource_mut::<Time<Virtual>>();
        if paused {
            time.pause();
        } else {
            time.unpause();
        }
        world.resource_mut::<Self>().paused = paused;
    }
}

#[cfg(test)]
mod tests;
