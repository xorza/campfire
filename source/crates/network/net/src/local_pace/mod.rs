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

/// Applies a local match's `Pace` to an app's clock, its client's or its local server's, at the
/// start of each frame, before the frame's time advances: a pause stops `Time<Virtual>`, so no
/// fixed tick runs; the pace's rate, the session's `rate` times its speed at most what its server
/// sustains, becomes the timelines', which the stack's `SetTickRate` gives `Time<Fixed>` and the
/// timelines while the sim keeps the session's, and bounds a frame's time to `frame_most` of it,
/// so a frame runs as many ticks at most at every rate (08-sessions.md, The pace sets the tick
/// rate).
#[derive(Debug)]
pub struct LocalPacePlugin {
    pub pace: Arc<Pace>,
    pub tick_rate: TickRate,
}

/// The pace's application to the app's clock in `First`, which a system that holds the pace goes
/// before.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct PaceSystems;

/// The pace an app follows, of a session at `tick_rate`, and the pause and the rate it applied
/// last.
#[derive(Resource, Debug)]
struct Paced {
    pace: Arc<Pace>,
    tick_rate: TickRate,
    paused: bool,
    rate: TickRate,
}

/// The most time a frame advances its clock by at `rate`: `SimTick::FRAME_MOST` ticks. The one
/// source of `Time<Virtual>::max_delta`, on the server and the client, at every speed.
pub(crate) fn frame_most(rate: TickRate) -> Duration {
    let ticks = u32::try_from(SimTick::FRAME_MOST.get()).expect("a frame's ticks fit a u32");
    rate.period() * ticks
}

impl Plugin for LocalPacePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Paced {
            pace: Arc::clone(&self.pace),
            tick_rate: self.tick_rate,
            paused: false,
            rate: self.tick_rate,
        });
        app.add_systems(First, Paced::apply.in_set(PaceSystems).before(TimeSystems));
    }
}

impl Paced {
    fn apply(world: &mut World) {
        let paced = world.resource::<Self>();
        let (paused, rate) = (paced.pace.is_paused(), paced.pace.rate(paced.tick_rate));
        let (was_paused, was_rate) = (paced.paused, paced.rate);
        if paused != was_paused {
            let mut time = world.resource_mut::<Time<Virtual>>();
            if paused {
                time.pause();
            } else {
                time.unpause();
            }
        }
        if rate != was_rate {
            world.trigger(SetTickRate(rate));
            let mut time = world.resource_mut::<Time<Virtual>>();
            time.set_max_delta(frame_most(rate));
        }
        let mut paced = world.resource_mut::<Self>();
        paced.paused = paused;
        paced.rate = rate;
    }
}

#[cfg(test)]
mod tests;
