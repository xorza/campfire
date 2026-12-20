use core::num::{NonZeroU32, NonZeroU64};
use core::time::Duration;
use std::sync::Arc;
use std::time::Instant;

use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Res, ResMut};
use bevy_time::{Real, Time};
use campfire_host::Pace;
use campfire_runner::Session;

/// A server's work over windows of its frames, which gives its pace the rate it sustains
/// (08-sessions.md, A server plays at the rate it sustains, and its clients at its rate).
#[derive(Resource, Debug)]
pub(super) struct ServerLoad {
    pace: Arc<Pace>,
    /// When the frame that runs started, by the OS's clock, as its cost is real time.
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
    pub(super) const fn new(pace: Arc<Pace>) -> Self {
        Self {
            pace,
            frame_started: None,
            next_tick: None,
            window: LoadWindow {
                real: Duration::ZERO,
                work: Duration::ZERO,
                ticks: 0,
                sustained: None,
            },
        }
    }

    /// A frame starts, first in `First`.
    pub(super) fn start(mut load: ResMut<'_, Self>) {
        load.frame_started = Some(Instant::now());
    }

    /// The frame ends, in `Last`: its work and its ticks join the window, and a window's end
    /// that moved the rate the server sustains gives it to the pace.
    pub(super) fn end(
        mut load: ResMut<'_, Self>,
        real: Res<'_, Time<Real>>,
        session: Option<Res<'_, Session>>,
    ) {
        let started = load
            .frame_started
            .take()
            .expect("a frame ends after it starts");
        let next = session.map(|session| session.next_tick().get());
        // A load of a save winds the session back: its frame ran no tick.
        let ticks = next
            .zip(load.next_tick)
            .map_or(0, |(next, last)| next.saturating_sub(last));
        load.next_tick = next;
        if let Some(hz) = load.window.take(real.delta(), started.elapsed(), ticks) {
            load.pace.sustain(hz);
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
mod tests {
    use super::*;

    /// 25 ticks that took 250 ms of work, 10 ms each, are 100 Hz at a full load and 75 Hz at
    /// three quarters, given at the window's end, 500 ms of real time, and not before. The next
    /// window's 80 Hz is within an eighth of 75, 65.6 to 84.4, so the rate stands, and 90 Hz
    /// moves it; a window that ran no tick, a paused match's, moves nothing; and a tick of 2 s
    /// is 1 Hz at the least.
    #[test]
    fn a_window_gives_the_rate_its_work_sustains_once_it_moved_past_an_eighth() {
        let ms = Duration::from_millis;
        let hz = |hz| NonZeroU32::new(hz).unwrap();
        let mut window = LoadWindow::default();
        assert_eq!(window.take(ms(250), ms(125), 12), None);
        assert_eq!(window.take(ms(250), ms(125), 13), Some(hz(75)));
        // 32 ticks in 300 ms: 32 · 3 / (4 · 0.3) = 80 Hz.
        assert_eq!(window.take(ms(500), ms(300), 32), None);
        // 36 ticks in 300 ms: 90 Hz.
        assert_eq!(window.take(ms(500), ms(300), 36), Some(hz(90)));
        assert_eq!(window.take(ms(500), ms(0), 0), None);
        assert_eq!(window.take(ms(2_000), ms(2_000), 1), Some(hz(1)));
        // 65 Hz past 75 Hz's band below: 26 ticks in 300 ms.
        let mut window = LoadWindow::default();
        window.take(ms(500), ms(250), 25);
        assert_eq!(window.take(ms(500), ms(300), 26), Some(hz(65)));
    }
}
