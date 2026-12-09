use std::collections::VecDeque;

use campfire_console::{ConsoleEvent, EventLevel};

/// The latest events of a game's log, of which the oldest goes as one comes past
/// [`Self::EVENTS`].
#[derive(Debug, Default)]
pub(crate) struct EventRing {
    events: VecDeque<ConsoleEvent>,
}

/// Which of a game's events a read takes: at a level or above, of a target's prefix, of a tick
/// or after, the latest `limit`.
#[derive(Debug, Clone)]
pub(crate) struct EventFilter {
    pub(crate) level: EventLevel,
    pub(crate) target: Option<String>,
    pub(crate) since_tick: Option<u64>,
    pub(crate) limit: usize,
}

impl EventFilter {
    fn takes(&self, event: &ConsoleEvent) -> bool {
        event.level >= self.level
            && (self.target.as_ref()).is_none_or(|target| event.target.starts_with(target))
            && (self.since_tick).is_none_or(|since| event.tick.is_some_and(|tick| tick >= since))
    }
}

impl EventRing {
    /// The most events it keeps.
    pub(crate) const EVENTS: usize = 4096;

    /// The errors a failure of an exited game names.
    pub(crate) const LAST_ERRORS: usize = 5;

    pub(crate) fn push(&mut self, event: ConsoleEvent) {
        if self.events.len() == Self::EVENTS {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }

    /// The latest events `filter` takes, the oldest first.
    pub(crate) fn latest(&self, filter: &EventFilter) -> Vec<ConsoleEvent> {
        let mut taken: Vec<ConsoleEvent> = (self.events.iter().rev())
            .filter(|event| filter.takes(event))
            .take(filter.limit)
            .cloned()
            .collect();
        taken.reverse();
        taken
    }

    /// Its last errors, the oldest first, a line each of its target and its message.
    pub(crate) fn last_errors(&self) -> String {
        let mut errors: Vec<String> = (self.events.iter().rev())
            .filter(|event| event.level == EventLevel::Error)
            .take(Self::LAST_ERRORS)
            .map(|event| {
                format!(
                    "{}: {}",
                    event.target,
                    event.message.as_deref().unwrap_or("")
                )
            })
            .collect();
        errors.reverse();
        errors.join("\n")
    }
}

#[cfg(test)]
mod tests;
