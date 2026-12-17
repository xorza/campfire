use std::num::NonZeroU32;

use campfire_common::{Tick, Ticks};
use campfire_sim::MatchRate;

/// The announcements under way, as Zero Hour's `Eva` keeps its checks, stepped once a tick as
/// `Eva::update` runs once a logic frame (02-engine-core.md, An announcement waits its turn): each
/// due one comes in, unless one of it is under way already, waits to be told, told it is not told
/// again until its pause ends, and waiting past its expiry it is dropped; while no announcement
/// speaks, the waiting one of the highest priority is told, the first to come of equals. At most
/// one of each announcement, so as many as the announcer holds.
#[derive(Debug, Default)]
pub(super) struct AnnouncerQueue {
    checks: Vec<AnnounceCheck>,
}

/// The times of an announcement: its priority, its pause, and its expiry, none for as long as it
/// takes, as the announcer gives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct AnnounceTimes {
    pub(super) priority: NonZeroU32,
    pub(super) pause_ms: u32,
    pub(super) expiry_ms: Option<u32>,
}

/// A step of the queue: its tick, the match's rate, which counts the times in ticks rounded up,
/// as `parseDurationUnsignedInt` counts them in frames, the announcements due, a bit each by its
/// place, and whether an announcement speaks still.
#[derive(Debug, Clone, Copy)]
pub(super) struct QueueStep {
    pub(super) now: Tick,
    pub(super) rate: MatchRate,
    pub(super) due: u64,
    pub(super) speaking: bool,
}

/// An announcement under way: its place, and where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AnnounceCheck {
    at: usize,
    state: CheckState,
}

/// Where an announcement under way stands: waiting since its tick, or told, quiet until its tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CheckState {
    Waiting { since: Tick },
    Told { until: Tick },
}

impl AnnouncerQueue {
    /// The least an announcement told is under way.
    const LEAST_PAUSE: Ticks = Ticks::new(2);

    /// A queue of `count` announcements, none under way.
    pub(super) fn new(count: usize) -> Self {
        assert!(
            count <= u64::BITS as usize,
            "a bit of a step's due for each"
        );
        Self {
            checks: Vec::with_capacity(count),
        }
    }

    /// Steps the queue of the announcements of `times` by `step`, as `Eva::update` checks each
    /// message in its order and `processPlayingMessages` plays one, whose ends a step that skips
    /// ticks reads as the steps between would: one told is gone once its pause ended, and two
    /// ticks at the least, as `Eva` erases a played check, at the earliest, in the frame after it
    /// played, before the next may come in; one waiting is gone from its expiry on, after the due
    /// ones of its tick come in, as `Eva` erases it after it checks them; a due one of none under
    /// way comes in; and while none speaks, the waiting one of the highest priority is told, its
    /// place given. None while one speaks, or of none waiting.
    pub(super) fn step(&mut self, times: &[AnnounceTimes], step: QueueStep) -> Option<usize> {
        debug_assert!(self.checks.capacity() >= times.len());
        let QueueStep {
            now,
            rate,
            due,
            speaking,
        } = step;
        let lasts = |at: usize, since: Tick| {
            let expiry = times[at].expiry_ms.map(|ms| rate.window(u64::from(ms)));
            expiry.map_or_else(|| now.after(Ticks::ONE), |expiry| since.after(expiry))
        };
        self.checks.retain(|check| match check.state {
            CheckState::Told { until } => until > now,
            CheckState::Waiting { since } => lasts(check.at, since) >= now,
        });
        for at in 0..times.len() {
            if due & (1 << at) != 0 && !self.checks.iter().any(|check| check.at == at) {
                self.checks.push(AnnounceCheck {
                    at,
                    state: CheckState::Waiting { since: now },
                });
            }
        }
        self.checks.retain(|check| match check.state {
            CheckState::Told { .. } => true,
            CheckState::Waiting { since } => lasts(check.at, since) > now,
        });
        if speaking {
            return None;
        }
        let mut told: Option<&mut AnnounceCheck> = None;
        for check in &mut self.checks {
            let waits = matches!(check.state, CheckState::Waiting { .. });
            let priority = times[check.at].priority;
            if waits
                && told
                    .as_ref()
                    .is_none_or(|told| priority > times[told.at].priority)
            {
                told = Some(check);
            }
        }
        let told = told?;
        let pause = rate.window(u64::from(times[told.at].pause_ms));
        told.state = CheckState::Told {
            until: now.after(pause.max(Self::LEAST_PAUSE)),
        };
        Some(told.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_highest_waiting_is_told_while_none_speaks_each_quiet_for_its_pause_and_dropped_at_its_expiry()
     {
        // At 20 ticks a second, a tick of 50 ms; a time between two rounds up.
        let rate = MatchRate::new(NonZeroU32::new(20).unwrap());
        let times = |priority, pause_ms, expiry_ms| AnnounceTimes {
            priority: NonZeroU32::new(priority).unwrap(),
            pause_ms,
            expiry_ms,
        };
        // A loss of priority 1, low power of 2, and an attack of 7, each quiet 10 ticks after it
        // is told, 451 to 500 ms; the loss expires after 3 ticks, 150 ms, the attack never.
        let all = [
            times(1, 451, Some(150)),
            times(2, 500, Some(150)),
            times(7, 500, None),
        ];
        let mut queue = AnnouncerQueue::new(all.len());
        let mut step = |now, due, speaking| {
            let now = Tick::new(now);
            queue.step(
                &all,
                QueueStep {
                    now,
                    rate,
                    due,
                    speaking,
                },
            )
        };
        // The three due at once: the attack first, then, the speech done, low power, then the
        // loss, though it waited 2 ticks, under its expiry.
        assert_eq!(step(0, 0b111, false), Some(2));
        assert_eq!(step(1, 0, true), None);
        assert_eq!(step(2, 0, false), Some(1));
        // The attack again within its pause, and twice in a step, is one under way: told already,
        // it waits not.
        assert_eq!(step(2, 0b100, true), None);
        assert_eq!(step(2, 0, false), Some(0));
        assert_eq!(step(3, 0, false), None);
        // Its pause ends at 10: due at 9 it is under way still, at 10 it comes in and is told.
        assert_eq!(step(9, 0b100, false), None);
        assert_eq!(step(10, 0b100, false), Some(2));
        // The loss due at 20 waits while the attack speaks, through 22 within its expiry of 3,
        // and at 23 it goes, its expiry reached, though a step skipped the ticks between.
        assert_eq!(step(20, 0b001, true), None);
        assert_eq!(step(22, 0, true), None);
        assert_eq!(step(23, 0, false), None);
        // Two of one priority: the first to come. Of a pause of 0, one told is under way for two
        // ticks, so due again the tick after it is not told, and two after it is.
        let even = [times(2, 0, None), times(2, 0, None)];
        let mut queue = AnnouncerQueue::new(2);
        let mut step = |now, due| {
            let now = Tick::new(now);
            let speaking = false;
            queue.step(
                &even,
                QueueStep {
                    now,
                    rate,
                    due,
                    speaking,
                },
            )
        };
        assert_eq!(step(0, 0b11), Some(0));
        assert_eq!(step(1, 0b01), Some(1));
        assert_eq!(step(2, 0b01), Some(0));
        assert_eq!(step(3, 0b01), None);
    }
}
