use core::num::{NonZeroU32, NonZeroU64};
use core::time::Duration;

use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Res, ResMut};
use bevy_time::{Real, Time};
use campfire_net_core::Instant;
use campfire_net_timeline::Clock;
use campfire_runner::Session;

use crate::sim_server::server_pace::ServerPace;

/// A server's work over windows of its frames, which gives its pace the rate it sustains
/// (08-sessions.md, A server plays at the rate it sustains, and its clients at its rate).
#[derive(Resource, Debug, Default)]
pub(super) struct ServerLoad {
    /// When the frame that runs started, by the OS's clock, as its cost is real time; none on a
    /// driven clock, whose frames cost no time it measures, and before the first update.
    frame_started: Option<Instant>,
    /// The session's next tick as the last frame ended.
    next_tick: Option<u64>,
    window: LoadWindow,
}

/// The frames of a window so far, and the rate the last window gave.
#[derive(Debug, Default)]
struct LoadWindow {
    real: Duration,
    work: Duration,
    ticks: u64,
    sustained: Option<NonZeroU32>,
}

impl ServerLoad {
    /// A frame starts, first in `First`.
    pub(super) fn start(mut load: ResMut<'_, Self>, clock: Res<'_, Clock>) {
        load.frame_started = clock.os_now();
    }

    /// The frame ends, in `Last`: its work and its ticks join the window, and a window's end
    /// that moved the rate the server sustains gives it to the pace; a frame of no OS start, a
    /// driven clock's, joins none, so a driven run's rate is the pace's alone.
    pub(super) fn end(
        mut load: ResMut<'_, Self>,
        mut pace: ResMut<'_, ServerPace>,
        real: Res<'_, Time<Real>>,
        clock: Res<'_, Clock>,
        session: Option<Res<'_, Session>>,
    ) {
        let next = session.map(|session| session.next_tick().get());
        // A load of a save winds the session back: its frame ran no tick.
        let ticks = next
            .zip(load.next_tick)
            .map_or(0, |(next, last)| next.saturating_sub(last));
        load.next_tick = next;
        let Some((started, now)) = load.frame_started.take().zip(clock.os_now()) else {
            return;
        };
        if let Some(hz) = load.window.take(real.delta(), now - started, ticks) {
            pace.sustain(hz);
        }
    }
}

impl LoadWindow {
    /// The real time a window spans: long enough to hold several frames at the slowest rate a
    /// server falls to, short enough that a burst it starts in ends soon.
    const LENGTH: Duration = Duration::from_millis(500);
    /// The share of its time a server works at the rate it sustains, 3/4, so a window whose ticks
    /// cost a third more than the last still fits.
    const LOAD: (u128, u128) = (3, 4);

    /// Takes a frame of `real` time since the last, which worked `work` and ran `ticks`: at the
    /// window's end, the rate the server sustains, when it moved past an eighth of the last.
    fn take(&mut self, real: Duration, work: Duration, ticks: u64) -> Option<NonZeroU32> {
        self.real += real;
        self.work += work;
        self.ticks += ticks;
        if self.real < Self::LENGTH {
            return None;
        }
        let (work, ticks) = (self.work, self.ticks);
        (self.real, self.work, self.ticks) = (Duration::ZERO, Duration::ZERO, 0);
        if ticks == 0 || work.is_zero() {
            return None;
        }
        let hz = Self::sustained_hz(ticks, work);
        let moved = self.sustained.is_none_or(|last| {
            let (hz, last) = (NonZeroU64::from(hz).get(), NonZeroU64::from(last).get());
            8 * hz < 7 * last || 8 * hz > 9 * last
        });
        moved.then(|| {
            self.sustained = Some(hz);
            hz
        })
    }

    /// The whole hertz at which `ticks` that took `work` load the server by [`Self::LOAD`]:
    /// `ticks · 3 · 10⁹ / (4 · work ns)`, rounded down, 1 Hz at the least.
    fn sustained_hz(ticks: u64, work: Duration) -> NonZeroU32 {
        let (share, whole) = Self::LOAD;
        let hz = u128::from(ticks) * share * 1_000_000_000 / (whole * work.as_nanos());
        NonZeroU32::new(u32::try_from(hz).unwrap_or(u32::MAX)).unwrap_or(NonZeroU32::MIN)
    }
}

#[cfg(test)]
mod tests;
