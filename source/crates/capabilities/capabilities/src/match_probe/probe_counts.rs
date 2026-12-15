use std::fmt;

use campfire_production::Activity;
use serde::{Deserialize, Serialize};

use crate::match_probe::ProbeState;

/// The counts of units by what they do, as a probe reads it, and of the walkers among them that
/// are stuck.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeCounts {
    pub idle: u64,
    pub walking: u64,
    pub stuck: u64,
    pub working: u64,
    pub fighting: u64,
    pub acting: u64,
}

impl ProbeCounts {
    /// Counts a unit that does `doing`, a walker stuck when `stuck`.
    pub(crate) const fn count(&mut self, doing: Activity, stuck: bool) {
        let counted = match doing {
            Activity::Idle => &mut self.idle,
            Activity::Walking => &mut self.walking,
            Activity::Working => &mut self.working,
            Activity::Fighting => &mut self.fighting,
            Activity::Acting => &mut self.acting,
        };
        *counted += 1;
        if stuck {
            self.stuck += 1;
        }
    }
}

impl fmt::Display for ProbeCounts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            idle,
            walking,
            stuck,
            working,
            fighting,
            acting,
        } = *self;
        let name = |state: ProbeState| state.name();
        write!(
            f,
            "{idle} {}, {walking} {} ({stuck} {}), {working} {}, {fighting} {}, {acting} {}",
            name(ProbeState::Idle),
            name(ProbeState::Walking),
            name(ProbeState::Stuck),
            name(ProbeState::Working),
            name(ProbeState::Fighting),
            name(ProbeState::Acting),
        )
    }
}
