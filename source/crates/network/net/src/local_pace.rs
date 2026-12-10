use std::sync::Arc;
use std::time::Duration;

use bevy_app::{App, First, Plugin};
use bevy_ecs::resource::Resource;
use bevy_ecs::schedule::{IntoScheduleConfigs, SystemSet};
use bevy_ecs::world::World;
use bevy_time::{Time, TimeSystems, Virtual};
use campfire_host::{Pace, PaceSpeed};
use campfire_math::TickRate;
use campfire_net_timeline::SetTickRate;
use campfire_sim::SimTick;

/// Applies a local match's `Pace` to an app's clock, its client's or its local server's, at the
/// start of each frame, before the frame's time advances: a pause stops `Time<Virtual>`, so no
/// fixed tick runs; a speed makes the timelines' rate the session's `rate` times it, which the
/// stack's `SetTickRate` gives `Time<Fixed>` and the timelines while the sim keeps the session's,
/// and bounds a frame's time to `frame_most` of that rate, so a frame runs as many ticks at most
/// at every speed (08-sessions.md, The pace sets the tick rate).
#[derive(Debug)]
pub struct LocalPacePlugin {
    pub pace: Arc<Pace>,
    pub tick_rate: TickRate,
}

/// The pace's application to the app's clock in `First`, which a system that holds the pace goes
/// before.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct PaceSystems;

/// The pace an app follows, and the one it applied last.
#[derive(Resource, Debug)]
struct Paced {
    pace: Arc<Pace>,
    tick_rate: TickRate,
    paused: bool,
    speed: PaceSpeed,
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
            speed: PaceSpeed::Normal,
        });
        app.add_systems(First, Paced::apply.in_set(PaceSystems).before(TimeSystems));
    }
}

impl Paced {
    fn apply(world: &mut World) {
        let paced = world.resource::<Self>();
        let (paused, speed) = (paced.pace.is_paused(), paced.pace.speed());
        let (was_paused, was_speed, rate) = (paced.paused, paced.speed, paced.tick_rate);
        if paused != was_paused {
            let mut time = world.resource_mut::<Time<Virtual>>();
            if paused {
                time.pause();
            } else {
                time.unpause();
            }
        }
        if speed != was_speed {
            let new = speed.rate(rate);
            world.trigger(SetTickRate(new));
            let mut time = world.resource_mut::<Time<Virtual>>();
            time.set_max_delta(frame_most(new));
        }
        let mut paced = world.resource_mut::<Self>();
        paced.paused = paused;
        paced.speed = speed;
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use bevy_time::TimePlugin;

    use super::*;

    #[test]
    fn a_frames_bound_is_nine_ticks_of_the_clocks_rate_at_every_speed() {
        // At 30 ticks a second a tick is 33,333,333 ns, and a frame's 9 are 299,999,997 ns.
        let rate = TickRate::hertz(NonZeroU32::new(30).unwrap());
        assert_eq!(frame_most(rate), Duration::from_nanos(299_999_997));
        let pace = Arc::new(Pace::default());
        let mut app = App::new();
        app.add_plugins(TimePlugin);
        app.add_plugins(LocalPacePlugin {
            pace: Arc::clone(&pace),
            tick_rate: rate,
        });
        let bound = |app: &App| app.world().resource::<Time<Virtual>>().max_delta();
        // Each speed bounds the frame to 9 ticks of its own rate, and the way back to normal
        // gives the normal bound again, to the nanosecond, as no bound is scaled from the last.
        for speed in PaceSpeed::ALL {
            pace.set_speed(speed);
            app.update();
            assert_eq!(bound(&app), frame_most(speed.rate(rate)), "{speed:?}");
            pace.set_speed(PaceSpeed::Normal);
            app.update();
            assert_eq!(bound(&app), Duration::from_nanos(299_999_997), "{speed:?}");
        }
    }
}
