use campfire_script::ListPlace;

use crate::timer_id::TimerId;
use crate::timers::Timers;

/// The timers a call of a mode's script counts against `Timers::MOST`: the names its script holds
/// as the match held them when the call began, with those the call set and cancelled since, and
/// how many the mode's other scripts hold. A call's effects apply before the next call begins, so
/// what the batch's earlier calls set is the match's.
#[derive(Debug, Default)]
pub(crate) struct CallTimers {
    names: Vec<TimerId>,
    others: usize,
}

impl CallTimers {
    /// Readies it for a call of `script`, as `timers` hold the match's timers.
    pub(crate) fn begin(&mut self, timers: &Timers, script: ListPlace) {
        self.names.clear();
        self.names.extend(timers.names_of(script));
        self.others = timers.count() - self.names.len();
    }

    /// Whether the call may set the timer `name`: one its script holds, which it sets again, or
    /// one more within `Timers::MOST`.
    pub(crate) fn fits(&self, name: TimerId) -> bool {
        self.names.contains(&name) || self.others + self.names.len() < Timers::MOST
    }

    /// Counts the timer `name` the call set.
    pub(crate) fn set(&mut self, name: TimerId) {
        debug_assert!(self.fits(name), "a call sets a timer that fits");
        if !self.names.contains(&name) {
            self.names.push(name);
        }
    }

    /// Counts the timer `name` the call cancelled.
    pub(crate) fn cancel(&mut self, name: TimerId) {
        self.names.retain(|&held| held != name);
    }
}
