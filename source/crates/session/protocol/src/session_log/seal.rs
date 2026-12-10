//! The seal of a log's tick.

use crate::player_input::PlayerInput;
use crate::session_log::journal::Journal;
use crate::session_log::{SessionLog, journal_kinds};

impl SessionLog {
    /// Closes the next tick to new entries and gives the inputs applied in it, by player slot, then
    /// in the order logged; `sealed_changes` then gives the changes of a player slot's controller
    /// in it.
    pub fn seal_tick(
        &mut self,
        journal: Option<&mut Journal>,
    ) -> impl ExactSizeIterator<Item = PlayerInput<'_>> {
        self.seal(journal);
        self.schedule
            .due()
            .iter()
            .map(|&index| self.entries.input(index))
    }

    /// Closes the next tick to new entries, and has the schedule give the inputs applied in it.
    fn seal(&mut self, journal: Option<&mut Journal>) {
        let tick = self.next_tick();
        self.room
            .took_tick(tick.get() - self.segments.last_start().tick.get());
        self.record.clear();
        self.record.push(journal_kinds::JOURNAL_SEALED);
        self.journal_record(journal);
        self.entries.seal(self.entries.len());
        self.server_since = 0;
        let first = self.changes.partition_point(|change| change.tick < tick);
        let after = self.changes.partition_point(|change| change.tick <= tick);
        self.sealed_changes = first..after;
        self.schedule.seal(tick);
    }
}
