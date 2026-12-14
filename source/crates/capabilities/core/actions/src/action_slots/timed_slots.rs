//! A unit's slots with their times, a bundle of its own.
use bevy_ecs::bundle::Bundle;

use campfire_common::Tick;

use crate::action_book::ActionBook;
use crate::action_slots::ActionSlots;
use crate::action_slots::action_progress::ActionProgress;
use crate::action_slots::slot_times::SlotTimes;

/// A unit's slots with their times, and nothing under way, as a unit gains slots or spawns with
/// them.
#[derive(Bundle, Debug)]
pub struct TimedSlots {
    times: SlotTimes,
    progress: ActionProgress,
    slots: ActionSlots,
}

impl TimedSlots {
    /// `slots`, each ready at once, as a unit gains them.
    pub fn new(slots: ActionSlots) -> Self {
        Self {
            times: SlotTimes::ready(&slots),
            progress: ActionProgress::default(),
            slots,
        }
    }

    /// `slots` of a unit that spawns with them at `now`, each whose action, by `book`, starts
    /// cooling on its cooldown (04-capabilities/actions.md, An action may start cooling).
    pub fn spawned(slots: ActionSlots, book: &ActionBook, now: Tick) -> Self {
        Self {
            times: SlotTimes::spawned(&slots, book, now),
            progress: ActionProgress::default(),
            slots,
        }
    }
}
