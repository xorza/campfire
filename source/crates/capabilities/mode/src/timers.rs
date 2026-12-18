use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_common::{Tick, Ticks};
use campfire_names::MatchNames;
use campfire_script::{ListPlace, StateType, StateValue};
use campfire_sim::SimResource;
use campfire_values::NameId;
use serde::{Deserialize, Serialize};

use crate::match_mode::MatchMode;
use crate::timer_id::TimerId;

/// The mode's timers, earliest first, each of the script that set it (03-game-scripting.md, Rules
/// scripts in order). Times count ticks from the match start, as `SimTick::start` and
/// `SimTick::end` give them: the Mode stage is at its tick's end, so a timer never fires early.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timers {
    /// Sorted by due time, then by when each was set, the latest first: the earliest fires from
    /// the end.
    timers: Vec<Timer>,
    /// Orders timers due at the same time by when they were set.
    next_seq: u64,
}

/// A timer: the place in the mode's list of the script that set it, whose `on_timer` receives its
/// name and data, when it is due, and its period if it repeats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timer {
    pub script: ListPlace,
    pub name: TimerId,
    pub due: Tick,
    seq: u64,
    /// In ticks, when it repeats.
    pub every: Option<Ticks>,
    /// `None` for `()`.
    pub data: Option<StateValue>,
}

/// Which timer a call runs for: its number among all the match set, which no other timer takes.
/// Not state: it lives for the one call (03-game-scripting.md, A timer fires by its own number).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Firing(u64);

/// A timer a call sets: the place in the mode's list of the call's script, the name and data its
/// `on_timer` receives, the ticks until it is first due, and its period, when it repeats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimerStart {
    pub script: ListPlace,
    pub name: TimerId,
    pub after: Ticks,
    pub every: Option<Ticks>,
    /// `None` for `()`.
    pub data: Option<StateValue>,
}

impl Timer {
    /// What names this timer to `Timers::fire`.
    pub const fn firing(&self) -> Firing {
        Firing(self.seq)
    }
}

impl Timers {
    /// Sets the timer `start` gives, `after` ticks from `now`.
    pub fn set(&mut self, now: Tick, start: TimerStart) {
        let TimerStart {
            script,
            name,
            after,
            every,
            data,
        } = start;
        let timer = Timer {
            script,
            name,
            due: now.after(after),
            seq: self.next_seq,
            every,
            data,
        };
        self.next_seq += 1;
        self.insert(timer);
    }

    /// Puts `timer`, the last set, among the others: after those due later, before those due
    /// with it.
    fn insert(&mut self, timer: Timer) {
        let at = self.timers.partition_point(|held| held.due > timer.due);
        self.timers.insert(at, timer);
    }

    /// The earliest timer, when it is due at `now`.
    pub fn due(&self, now: Tick) -> Option<&Timer> {
        self.timers.last().filter(|timer| timer.due <= now)
    }

    /// Ends every timer of `name` that `script`, a place in the mode's list, set, the ones a call
    /// set before it among them.
    pub fn cancel(&mut self, script: ListPlace, name: TimerId) {
        self.timers
            .retain(|timer| (timer.script, timer.name) != (script, name));
    }

    /// Ends the timer `firing` names once its call ran, and sets it again when it repeats;
    /// nothing for a timer its own call cancelled. A timer its call left set is still the
    /// earliest: a call sets timers due now or later, which go before those due with them.
    pub fn fire(&mut self, firing: Firing) {
        let Some(mut timer) = self.timers.pop_if(|timer| timer.seq == firing.0) else {
            debug_assert!(
                self.timers.iter().all(|timer| timer.seq != firing.0),
                "a timer its call left set is the earliest"
            );
            return;
        };
        if let Some(every) = timer.every {
            timer.due = timer.due.after(every);
            timer.seq = self.next_seq;
            self.next_seq += 1;
            self.insert(timer);
        }
    }
}

impl SimResource for Timers {
    const NAME: &'static str = "mode.timers";

    // The earliest timer fires first only while they keep their order, and a new one is set last
    // among those due with it only while its number is the highest. A repeating timer of no
    // ticks would be due again as it fires, in the same tick, without end. A name the mode does
    // not declare has no text for `on_timer`, and a script past the mode's list no `on_timer`.
    // Data of an enum's member has no declaration to read it by, as a script's data is never one.
    fn check(&self, world: &World) -> bool {
        let names = world.resource::<MatchNames>().count::<TimerId>();
        let mode = world.get_resource::<MatchMode>();
        let scripts = mode.map_or(0, |mode| mode.schema.scripts.len());
        let ordered = self
            .timers
            .windows(2)
            .all(|two| (two[0].due, two[0].seq) > (two[1].due, two[1].seq));
        let each = self.timers.iter().all(|timer| {
            let repeats = timer.every.is_none_or(|every| every >= Ticks::ONE);
            let named = timer.name.index() < names && timer.script.index() < scripts;
            let data = (timer.data.as_ref()).is_none_or(|data| data.kind() != StateType::Enum);
            timer.seq < self.next_seq && repeats && named && data
        });
        ordered && each && self.next_seq <= Tick::LIMIT.get()
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::timers::{Timer, Timers};

    impl Timers {
        /// The timers, to change as a flawed snapshot holds them.
        pub const fn timers_mut(&mut self) -> &mut Vec<Timer> {
            &mut self.timers
        }

        /// The sequence number the next timer takes, to change as a flawed snapshot holds it.
        pub const fn next_seq_mut(&mut self) -> &mut u64 {
            &mut self.next_seq
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The timer `name` a call of tick `now` sets, due `after` ticks on.
    fn set(timers: &mut Timers, now: u64, name: TimerId, after: u64, every: Option<u64>) {
        let start = TimerStart {
            script: ListPlace::FIRST,
            name,
            after: Ticks::new(after),
            every: every.map(Ticks::new),
            data: None,
        };
        timers.set(Tick::new(now), start);
    }

    /// The name and the due tick of each timer, the earliest first.
    fn held(timers: &Timers) -> Vec<(TimerId, u64)> {
        (timers.timers.iter().rev())
            .map(|timer| (timer.name, timer.due.get()))
            .collect()
    }

    #[test]
    fn a_timer_fires_by_its_own_number_whatever_its_call_did() {
        // A repeats every 3 ticks from tick 3, and B is due once at tick 30.
        let [a, b] = [0, 1].map(TimerId::at);
        let mut timers = Timers::default();
        set(&mut timers, 0, a, 3, Some(3));
        set(&mut timers, 0, b, 30, None);
        assert!(timers.due(Tick::new(2)).is_none());
        let firing = timers.due(Tick::new(3)).unwrap().firing();
        assert_eq!(timers.due(Tick::new(3)).unwrap().name, a);

        // With no cancel, its fire sets it again a period on.
        let mut fired = timers.clone();
        fired.fire(firing);
        assert_eq!(held(&fired), [(a, 6), (b, 30)]);

        // Its own call cancelled it: its fire ends no other timer.
        let mut cancelled = timers.clone();
        cancelled.cancel(ListPlace::FIRST, a);
        cancelled.fire(firing);
        assert_eq!(held(&cancelled), [(b, 30)]);
        assert!(cancelled.due(Tick::new(3)).is_none());
        assert_eq!(cancelled.due(Tick::new(30)).unwrap().name, b);

        // Its call cancelled it and set it again: the new timer is another, which stays.
        let mut set_again = timers.clone();
        set_again.cancel(ListPlace::FIRST, a);
        set(&mut set_again, 3, a, 3, Some(3));
        set_again.fire(firing);
        assert_eq!(held(&set_again), [(a, 6), (b, 30)]);

        // The only timer, cancelled by its call, leaves none, where a pop of the last had none
        // to take.
        let mut alone = Timers::default();
        set(&mut alone, 0, a, 3, Some(3));
        let firing = alone.due(Tick::new(3)).unwrap().firing();
        alone.cancel(ListPlace::FIRST, a);
        alone.fire(firing);
        assert_eq!(held(&alone), []);
    }
}
