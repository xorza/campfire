use std::time::Duration;

use bevy::app::{App, First, Plugin};
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Res, ResMut};
use bevy::time::{Fixed, Time, TimeSystems, Virtual};
use campfire_sim::MatchRate;

/// The context of the match's clock, `Time<ViewClock>`, which every drawing and sound of the
/// match moves by: it runs as many seconds as the sim's ticks last at the session's rate, at any
/// speed of a local match, and stands at a pause (02-engine-core.md, The match is drawn by its own
/// clock). It holds how long a tick lasts by it.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ViewClock {
    timestep: Duration,
}

/// Advances the match's clock at the start of each frame, after Bevy's own clocks.
#[derive(Debug)]
pub(crate) struct ViewClockPlugin;

impl Plugin for ViewClockPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Time<ViewClock>>();
        app.add_systems(First, ViewClock::advance.after(TimeSystems));
    }
}

impl ViewClock {
    /// The clock of ticks of `timestep`.
    pub(crate) const fn of(timestep: Duration) -> Self {
        Self { timestep }
    }

    /// How long a tick lasts by it, nothing before its first frame.
    pub(crate) const fn timestep(&self) -> Duration {
        self.timestep
    }

    /// Advances the clock by the frame's time, each of the ticks the app runs at its speed taken
    /// as long as one of the session's; before the match's rate is known, as the app's own.
    fn advance(
        (frame, fixed): (Res<'_, Time<Virtual>>, Res<'_, Time<Fixed>>),
        rate: Option<Res<'_, MatchRate>>,
        mut clock: ResMut<'_, Time<Self>>,
    ) {
        let paced = fixed.timestep();
        let own = rate.map_or(paced, |rate| rate.length());
        *clock.context_mut() = Self::of(own);
        clock.advance_by(Self::of_session(frame.delta(), own, paced));
    }

    /// `passed` of an app whose ticks last `paced`, as a session's whose ticks last `own`, down to
    /// a nanosecond: `passed` itself at the session's own speed.
    fn of_session(passed: Duration, own: Duration, paced: Duration) -> Duration {
        let nanos = passed.as_nanos() * own.as_nanos() / paced.as_nanos();
        Duration::from_nanos(u64::try_from(nanos).expect("a frame's time fits in u64 nanoseconds"))
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use bevy::time::{TimePlugin, TimeUpdateStrategy};

    use super::*;

    #[test]
    fn the_matchs_clock_runs_by_the_sessions_ticks_at_every_speed_and_stands_at_a_pause() {
        // Ticks of 1/32 s, 31.25 ms, and frames of 10 ms.
        let frame = Duration::from_millis(10);
        let tick = Duration::from_micros(31_250);
        let mut app = App::new();
        app.add_plugins((TimePlugin, ViewClockPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(frame))
            .insert_resource(MatchRate::new(NonZeroU32::new(32).unwrap()));
        let pace = |app: &mut App, timestep| {
            let mut fixed = app.world_mut().resource_mut::<Time<Fixed>>();
            fixed.set_timestep(timestep);
        };
        pace(&mut app, tick);
        app.update();
        let ran = |app: &mut App| {
            app.update();
            let clock = app.world().resource::<Time<ViewClock>>();
            assert_eq!(clock.context().timestep(), tick);
            clock.delta()
        };
        assert_eq!(ran(&mut app), frame);
        // Four times the speed: a tick each 7.8125 ms, so a frame of 10 ms is 40 ms of the match.
        pace(&mut app, tick / 4);
        assert_eq!(ran(&mut app), frame * 4);
        // Half the speed: a tick each 62.5 ms, so 5 ms.
        pace(&mut app, tick * 2);
        assert_eq!(ran(&mut app), frame / 2);
        app.world_mut().resource_mut::<Time<Virtual>>().pause();
        assert_eq!(ran(&mut app), Duration::ZERO);
    }
}
