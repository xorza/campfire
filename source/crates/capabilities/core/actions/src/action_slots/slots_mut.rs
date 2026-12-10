use bevy_ecs::query::QueryData;
use campfire_values::{ActionId, Rank};

use crate::action_slots::ActionSlots;
use crate::action_slots::action_progress::ActionProgress;
use crate::action_slots::action_progress::progress_dues::ProgressDues;
use crate::action_slots::slot_times::SlotTimes;
use crate::slot_kind::SlotKind;

/// A unit's slot table, to change, with the parts that follow each change of its slots: their
/// times, and what it has under way, one entry of each for each slot, so a change of the slots
/// changes the others with it, and none gets out of step.
#[derive(QueryData, Debug)]
#[query_data(mutable, derive(Debug))]
pub struct SlotsMut {
    slots: &'static mut ActionSlots,
    times: &'static mut SlotTimes,
    progress: &'static mut ActionProgress,
}

impl SlotsMutItem<'_, '_> {
    pub fn slots(&self) -> &ActionSlots {
        &self.slots
    }

    /// What the unit has under way, to change through its own mutators, which leave its slots.
    pub fn progress(&mut self) -> &mut ActionProgress {
        &mut self.progress
    }

    /// Puts `actions` in `kind` at `rank`, each ready at once, after the slots of that kind it
    /// has: the slots of later kinds, and an action under way or cut from one, move along.
    pub fn grant(&mut self, kind: SlotKind, actions: &[ActionId], rank: Option<Rank>) {
        let at = self
            .slots
            .insert(kind, ActionSlots::granted(kind, actions, rank));
        self.times.insert(at, actions.len());
        self.progress.slots_added(at, actions.len());
    }

    /// Puts `action`, or none, in `slot` afresh: ready at once, with no charges and no toggle
    /// on, as a slot an item fills or leaves; what is under way from the slot stops, a channel
    /// cut, which makes its unit due in `dues`.
    pub fn fill(&mut self, slot: u8, action: Option<ActionId>, dues: &mut ProgressDues<'_>) {
        self.progress.slot_emptied(slot, dues);
        self.slots.set_action(slot, action);
        self.times.reset(slot);
    }

    /// Empties `slot` as the cast that just resolved from it spent the last use of what filled
    /// it: ready at once, as `fill` leaves it, but with the channel that cast began running on
    /// (04-capabilities/actions.md, A last use empties its slot under its channel).
    pub fn empty_spent(&mut self, slot: u8) {
        self.progress.slot_spent(slot);
        self.slots.set_action(slot, None);
        self.times.reset(slot);
    }

    /// Swaps slots `a` and `b`, each keeping its times; what is under way or cut from either
    /// follows it.
    pub fn swap(&mut self, a: u8, b: u8) {
        self.slots.swap(a, b);
        self.times.swap(a, b);
        self.progress.slots_swapped(a, b);
    }
}
