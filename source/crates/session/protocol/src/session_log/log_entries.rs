use std::ops::Range;

use campfire_common::{AfterLeave, PlayerSlot, Tick};

use crate::delegation::Delegation;
use crate::player_input::PlayerInput;
use crate::server_input::{LeaveReason, ServerInput};
use crate::session_log::paged_bytes::{BytesAt, BytesEnd, PagedBytes};
use crate::session_log::paged_vec::PagedVec;
use crate::session_log::wire::{at, offset};
use crate::signature::Signature;

/// What a session's log holds as it was logged: every player's packet and server input in the
/// order they came, the inputs and payloads they carry, the delegations the players held, and
/// where each sealed tick's entries end. The whole session's grows by pages, so a record never
/// copies the history before it.
#[derive(Debug, Default)]
pub(super) struct LogEntries {
    inputs: PagedVec<LoggedInput>,
    payloads: PagedBytes,
    packets: PagedVec<SignedInputs>,
    server: PagedVec<LoggedServer>,
    /// The packets and the server inputs, in the order they were logged.
    entries: PagedVec<Entry>,
    /// Each sealed tick whose entries end past those of the tick before it, in order: a tick
    /// that took no entry holds none, so the index is no longer than the entries, each of which
    /// holds a signature of the file, where a tick of none is one byte of it.
    tick_ends: PagedVec<TickEnd>,
    /// How many ticks are sealed from `first_tick` on.
    sealed: u32,
    /// The first tick sealed: 0, or the one before the checkpoint a log file starts at, so the
    /// count of ticks, which a `u32` holds, counts only those the file holds.
    first_tick: u64,
    /// Every delegation a player held, the header's and the joins' and renewals', which a
    /// player's controller and a join or a renewal name by index.
    delegations: Vec<Delegation>,
}

/// Where each of the log's buffers ends at a boundary: what a load cuts the log back to, and what
/// a server's log forgets the past before, as its journal holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct EntriesAt {
    pub(super) entries: u32,
    pub(super) inputs: u32,
    payloads: BytesEnd,
    packets: u32,
    server: u32,
    delegations: u32,
    /// The ticks sealed.
    ticks: u32,
    tick_ends: u32,
}

/// A sealed tick that took an entry, counted from the log's first, and where its entries end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TickEnd {
    tick: u32,
    end: u32,
}

#[derive(Debug)]
struct LoggedInput {
    player_slot: PlayerSlot,
    stamp: Tick,
    payload: BytesAt,
}

/// A player's packet: its inputs, and the signature over the chain head after the last.
#[derive(Debug)]
pub(super) struct SignedInputs {
    pub(super) inputs: Range<u32>,
    pub(super) signature: Signature,
}

/// A server input as logged, with its signature.
#[derive(Debug)]
pub(super) struct LoggedServer {
    pub(super) served: Served,
    pub(super) signature: Signature,
}

/// A logged server input, as the log holds it: a bot's commands by the input they are, and a
/// delegation by its index among the log's, so the log keeps each payload and delegation once.
#[derive(Debug, Clone, Copy)]
pub(super) enum Served {
    Bot {
        input: u32,
    },
    Join {
        player_slot: PlayerSlot,
        delegation: u32,
    },
    Renew {
        player_slot: PlayerSlot,
        delegation: u32,
    },
    Leave {
        player_slot: PlayerSlot,
        reason: LeaveReason,
        becomes: AfterLeave,
    },
    Connected {
        player_slot: PlayerSlot,
    },
    Disconnected {
        player_slot: PlayerSlot,
    },
}

/// A logged entry, by its place among the packets or the server inputs.
#[derive(Debug, Clone, Copy)]
pub(super) enum Entry {
    Packet(u32),
    Server(u32),
}

impl LogEntries {
    /// The tick that the entries logged now arrive before.
    pub(super) fn next_tick(&self) -> Tick {
        Tick::new(self.first_tick + u64::from(self.sealed))
    }

    /// How many entries the log holds.
    pub(super) fn len(&self) -> u32 {
        offset(self.entries.len())
    }

    /// Where the entries of the tick last sealed end, and those since start.
    pub(super) fn sealed_end(&self) -> u32 {
        self.tick_ends.last().map_or(0, |last| last.end)
    }

    /// Where the entries of `tick`, a sealed tick the entries hold, lie.
    pub(super) fn tick_range(&self, tick: Tick) -> Range<u32> {
        let start = tick
            .get()
            .checked_sub(1)
            .map_or(0, |before| self.tick_end(Tick::new(before)));
        start..self.tick_end(tick)
    }

    /// Where the entries of `tick`, a sealed tick, end: where those of the last tick at or
    /// before it that took any do, 0 with none.
    pub(super) fn tick_end(&self, tick: Tick) -> u32 {
        let since = tick.get() - self.first_tick;
        debug_assert!(since < u64::from(self.sealed), "a sealed tick");
        let after = self
            .tick_ends
            .partition_point(|ended| u64::from(ended.tick) <= since);
        after.checked_sub(1).map_or(0, |at| self.tick_ends[at].end)
    }

    /// How many entries were logged since the last tick was sealed.
    pub(super) fn since_sealed(&self) -> u32 {
        self.len() - self.sealed_end()
    }

    /// Whether no entry was logged since the last tick was sealed: where a checkpoint may come.
    pub(super) fn is_at_boundary(&self) -> bool {
        self.since_sealed() == 0
    }

    /// Each sealed tick and where its entries end, in order, of a log that forgot none.
    pub(super) fn tick_ends(&self) -> impl Iterator<Item = (Tick, u32)> + '_ {
        let mut ended = self.tick_ends.iter().peekable();
        let mut end = 0;
        (0..self.sealed).map(move |since| {
            if let Some(next) = ended.next_if(|next| next.tick == since) {
                end = next.end;
            }
            (Tick::new(self.first_tick + u64::from(since)), end)
        })
    }

    /// Seals the next tick, its entries ending at `end`.
    pub(super) fn seal(&mut self, end: u32) {
        debug_assert!(end <= self.len(), "a tick ends within the entries");
        let before = self.sealed_end();
        debug_assert!(end >= before, "a tick ends at or past the one before it");
        if end > before {
            self.tick_ends.push(TickEnd {
                tick: self.sealed,
                end,
            });
        }
        self.sealed = self.sealed.checked_add(1).expect("a log's ticks fit u32");
    }

    /// Starts the entries at the boundary before `tick`, a checkpoint's, as a log file that
    /// starts there holds none before it: the tick before `tick` is its first sealed, of no
    /// entry, where the entries since start.
    pub(super) fn start_at(&mut self, tick: Tick) {
        debug_assert!(
            self.entries.len() == 0 && self.sealed == 0,
            "entries start at a boundary before any is logged"
        );
        self.first_tick = tick
            .get()
            .checked_sub(1)
            .expect("a checkpoint's boundary after tick 0");
        self.sealed = 1;
    }

    /// Where its buffers end now.
    pub(super) fn at(&self) -> EntriesAt {
        EntriesAt {
            entries: self.len(),
            inputs: self.inputs_len(),
            payloads: self.payloads.end(),
            packets: offset(self.packets.len()),
            server: offset(self.server.len()),
            delegations: offset(self.delegations.len()),
            ticks: self.sealed,
            tick_ends: offset(self.tick_ends.len()),
        }
    }

    /// Drops what was logged after `end`, as a load goes back to its save.
    pub(super) fn truncate(&mut self, end: EntriesAt) {
        self.entries.truncate(at(end.entries));
        self.inputs.truncate(at(end.inputs));
        self.payloads.truncate(end.payloads);
        self.packets.truncate(at(end.packets));
        self.server.truncate(at(end.server));
        self.delegations.truncate(at(end.delegations));
        self.tick_ends.truncate(at(end.tick_ends));
        self.sealed = end.ticks;
    }

    /// Forgets the entries and the tick ends before `end`, and the inputs before `inputs`, at most
    /// `end`'s, with their payloads: the past a server's journal holds. Each item it keeps keeps
    /// its index, and the delegations stay.
    pub(super) fn forget_before(&mut self, end: EntriesAt, inputs: u32) {
        debug_assert!(
            inputs <= end.inputs,
            "the inputs kept start by the boundary"
        );
        self.entries.forget_before(at(end.entries));
        self.packets.forget_before(at(end.packets));
        self.server.forget_before(at(end.server));
        // The last tick before the boundary that took an entry stays, as the entries since it
        // count from its end.
        self.tick_ends
            .forget_before(at(end.tick_ends.saturating_sub(1)));
        let first = self.inputs.get(at(inputs)).map(|input| input.payload);
        self.inputs.forget_before(at(inputs));
        self.payloads.forget_before(first);
    }

    /// The index of `delegation` among the log's, the last that equals it.
    pub(super) fn delegation_index(&self, delegation: &Delegation) -> Option<u32> {
        let held = self
            .delegations
            .iter()
            .rposition(|held| held == delegation)?;
        Some(offset(held))
    }

    pub(super) fn entry(&self, index: u32) -> Entry {
        self.entries[at(index)]
    }

    /// The entries at `range`, in the order logged.
    pub(super) fn entries(&self, range: Range<u32>) -> impl Iterator<Item = Entry> + '_ {
        self.entries.range(at(range.start)..at(range.end)).copied()
    }

    pub(super) fn packet(&self, index: u32) -> &SignedInputs {
        &self.packets[at(index)]
    }

    pub(super) fn server(&self, index: u32) -> &LoggedServer {
        &self.server[at(index)]
    }

    /// How many inputs the log holds.
    pub(super) fn inputs_len(&self) -> u32 {
        offset(self.inputs.len())
    }

    /// The input `index` logged.
    pub(super) fn input(&self, index: u32) -> PlayerInput<'_> {
        let logged = &self.inputs[at(index)];
        PlayerInput {
            player_slot: logged.player_slot,
            stamp: logged.stamp,
            payload: self.payloads.get(logged.payload),
        }
    }

    /// The delegation of index `index`.
    pub(super) fn delegation(&self, index: u32) -> &Delegation {
        &self.delegations[at(index)]
    }

    /// Logs `input`'s payload, and gives its index.
    pub(super) fn push_input(&mut self, input: PlayerInput<'_>) -> u32 {
        let index = self.inputs_len();
        let payload = self.payloads.push(input.payload);
        self.inputs.push(LoggedInput {
            player_slot: input.player_slot,
            stamp: input.stamp,
            payload,
        });
        index
    }

    /// Keeps `delegation`, the header's, a join's or a renewal's, and gives its index.
    pub(super) fn push_delegation(&mut self, delegation: Delegation) -> u32 {
        let index = offset(self.delegations.len());
        self.delegations.push(delegation);
        index
    }

    /// Logs the packet of the inputs at `inputs`, signed by `signature`, as the next entry.
    pub(super) fn push_packet(&mut self, inputs: Range<u32>, signature: Signature) {
        self.entries.push(Entry::Packet(offset(self.packets.len())));
        self.packets.push(SignedInputs { inputs, signature });
    }

    /// Logs `served`, signed by `signature`, as the next entry.
    pub(super) fn push_server(&mut self, served: Served, signature: Signature) {
        self.entries.push(Entry::Server(offset(self.server.len())));
        self.server.push(LoggedServer { served, signature });
    }

    /// The server input `served` holds.
    pub(super) fn server_input(&self, served: Served) -> ServerInput<'_> {
        match served {
            Served::Bot { input } => {
                let input = self.input(input);
                ServerInput::Bot {
                    player_slot: input.player_slot,
                    payload: input.payload,
                }
            }
            Served::Join {
                player_slot,
                delegation,
            } => ServerInput::Join {
                player_slot,
                delegation: self.delegation(delegation).clone(),
            },
            Served::Renew {
                player_slot,
                delegation,
            } => ServerInput::Renew {
                player_slot,
                delegation: self.delegation(delegation).clone(),
            },
            Served::Leave {
                player_slot,
                reason,
                becomes,
            } => ServerInput::Leave {
                player_slot,
                reason,
                becomes,
            },
            Served::Connected { player_slot } => ServerInput::Connected { player_slot },
            Served::Disconnected { player_slot } => ServerInput::Disconnected { player_slot },
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::session_log::log_entries::{LogEntries, LoggedServer};

    impl LogEntries {
        /// Every server input logged so far, in the order logged.
        pub(crate) fn servers(&self) -> impl Iterator<Item = &LoggedServer> {
            self.server.iter()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Logs an entry, a server input of no payload.
    fn log_entry(entries: &mut LogEntries) {
        let player_slot = PlayerSlot::new(0);
        entries.push_server(
            Served::Connected { player_slot },
            Signature::from_bytes([0; 64]),
        );
    }

    #[test]
    fn a_tick_that_took_no_entry_holds_no_end() {
        // Four ticks sealed at the ends 0, 0, 2 and 2: the two entries came before tick 2, which
        // alone holds an end.
        let mut entries = LogEntries::default();
        entries.seal(0);
        entries.seal(0);
        let after_two = entries.at();
        log_entry(&mut entries);
        log_entry(&mut entries);
        assert_eq!(
            (entries.since_sealed(), entries.is_at_boundary()),
            (2, false)
        );
        entries.seal(2);
        entries.seal(2);
        let ends: Vec<TickEnd> = entries.tick_ends.iter().copied().collect();
        assert_eq!(ends, [TickEnd { tick: 2, end: 2 }]);
        let tick_ends: Vec<u32> = (0..4)
            .map(|tick| entries.tick_end(Tick::new(tick)))
            .collect();
        assert_eq!(tick_ends, [0, 0, 2, 2]);
        assert_eq!(entries.tick_range(Tick::new(0)), 0..0);
        assert_eq!(entries.tick_range(Tick::new(2)), 0..2);
        assert_eq!(entries.tick_range(Tick::new(3)), 2..2);
        assert_eq!(
            (entries.next_tick(), entries.sealed_end()),
            (Tick::new(4), 2)
        );
        let listed: Vec<(Tick, u32)> = entries.tick_ends().collect();
        let ticks = [0, 1, 2, 3].map(Tick::new);
        assert_eq!(
            listed,
            [(ticks[0], 0), (ticks[1], 0), (ticks[2], 2), (ticks[3], 2)]
        );
        // Cut back to where it stood after tick 1: two ticks, no entry and no end.
        entries.truncate(after_two);
        assert_eq!((entries.next_tick(), entries.len()), (Tick::new(2), 0));
        assert_eq!((entries.tick_ends.len(), entries.sealed_end()), (0, 0));
        // A million ticks of no entry hold no end.
        for _ in 0..1_000_000 {
            entries.seal(0);
        }
        assert_eq!(entries.next_tick(), Tick::new(1_000_002));
        assert_eq!(entries.tick_ends.len(), 0);
        assert_eq!(entries.tick_end(Tick::new(1_000_001)), 0);
    }

    #[test]
    fn entries_that_start_at_a_checkpoint_count_their_ticks_from_the_one_before_it() {
        // A file that starts at the boundary before tick 7: tick 6 is its first sealed, of no
        // entry, and the entries of tick 7 start at 0.
        let mut entries = LogEntries::default();
        entries.start_at(Tick::new(7));
        assert_eq!(
            (entries.next_tick(), entries.sealed_end()),
            (Tick::new(7), 0)
        );
        log_entry(&mut entries);
        entries.seal(1);
        assert_eq!(entries.tick_range(Tick::new(7)), 0..1);
        let listed: Vec<(Tick, u32)> = entries.tick_ends().collect();
        assert_eq!(listed, [(Tick::new(6), 0), (Tick::new(7), 1)]);
        // What came before a boundary forgotten, its last end stays, which the ticks since
        // count from.
        entries.seal(1);
        let boundary = entries.at();
        log_entry(&mut entries);
        entries.seal(2);
        entries.forget_before(boundary, boundary.inputs);
        assert_eq!(entries.tick_range(Tick::new(9)), 1..2);
        assert_eq!(entries.tick_end(Tick::new(8)), 1);
    }
}
