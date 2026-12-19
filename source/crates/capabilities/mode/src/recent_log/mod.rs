use std::collections::VecDeque;

use campfire_common::Tick;
use serde::{Deserialize, Serialize};

/// What the match gave every client to play once, in order: how many it gave, and its last `MOST`,
/// each with the tick it was given at, so a client that receives the log seldom plays each new one
/// of once (03-game-scripting.md, A cue plays once).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentLog<T, const MOST: usize> {
    given: u64,
    /// The latest last, at most `MOST`.
    recent: VecDeque<Logged<T>>,
}

/// An entry of a log, and the tick it was given at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Logged<T> {
    pub value: T,
    pub tick: Tick,
}

/// The log of a match that gave nothing yet.
impl<T, const MOST: usize> Default for RecentLog<T, MOST> {
    fn default() -> Self {
        Self {
            given: 0,
            recent: VecDeque::new(),
        }
    }
}

impl<T, const MOST: usize> RecentLog<T, MOST> {
    /// Holds `value`, given at `tick`, as the latest, the oldest it holds going past `MOST`.
    pub(crate) fn give(&mut self, value: T, tick: Tick) {
        if self.recent.len() == MOST {
            self.recent.pop_front();
        }
        self.recent.push_back(Logged { value, tick });
        self.given += 1;
    }

    /// How many the match gave.
    pub const fn given(&self) -> u64 {
        self.given
    }

    /// How many the match gave before `tick`, those it no longer holds among them.
    pub fn given_before(&self, tick: Tick) -> u64 {
        let later = self.recent.iter().rev();
        let later = later.take_while(|given| given.tick >= tick).count();
        self.given - u64::try_from(later).expect("as many as it holds at most")
    }

    /// Those the match gave after its first `played`, the oldest first: those it still holds, none
    /// for `played` at its count or past it.
    pub fn since(&self, played: u64) -> impl ExactSizeIterator<Item = &Logged<T>> + '_ {
        let new = self.given.saturating_sub(played);
        let held = usize::try_from(new).map_or(self.recent.len(), |new| new.min(self.recent.len()));
        self.recent.range(self.recent.len() - held..)
    }

    /// Whether a state it was read from may be a match's: no more held than given, nor than
    /// `MOST`, in the order of their ticks, each one `valid`.
    pub(crate) fn holds(&self, valid: impl Fn(&T) -> bool) -> bool {
        self.recent.len() <= MOST
            && self.recent.iter().is_sorted_by_key(|given| given.tick)
            && u64::try_from(self.recent.len()).is_ok_and(|held| held <= self.given)
            && self.recent.iter().all(|given| valid(&given.value))
    }
}

#[cfg(test)]
mod tests;
