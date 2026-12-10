use std::ops::Range;

use campfire_common::{PlayerSlot, Tick};

use crate::checkpoint::Checkpoint;
use crate::checkpoint::checkpoint_begun::CheckpointBegun;
use crate::control::{Control, Controller};
use crate::input_chain::InputChain;
use crate::main_key::MainKey;
use crate::player_slot_change::PlayerSlotChange;
use crate::player_slot_start::PlayerSlotStart;
use crate::server_input::InputPlace;
use crate::server_seed::ServerSeed;
use crate::server_seeds::ServerSeeds;
use crate::session_id::SessionId;
use crate::session_log::error::HeaderError;
use crate::session_log::file::{Growth, LogRoom, LoggedResult};
use crate::session_log::input_schedule::InputSchedule;
use crate::session_log::journal::Journal;
use crate::session_log::journal::journal_frames::MAX_RECORD;
use crate::session_log::log_entries::LogEntries;
use crate::session_log::log_entry::{HeldStart, LogEntry};
use crate::session_log::log_replay::LogReplay;
use crate::session_log::player_slot_control::{PlayerSlotControl, PlayerSlotState};
use crate::session_log::segments::Segments;
use crate::session_log::session_header::SessionHeader;
use crate::session_log::signature_checks::SignatureChecks;
use crate::session_log::wire::{len, offset, put};
use crate::session_result::SessionResult;
use crate::signer::Signer;

pub(crate) mod applied;
mod checked_carry;
mod checkpoints;
pub(crate) mod durable_head;
pub(crate) mod durable_heads;
pub(crate) mod error;
mod file;
mod input_schedule;
pub(crate) mod journal;
mod journal_kinds;
mod journal_records;
pub(crate) mod journal_replay;
pub(crate) mod journal_shape;
mod log_entries;
pub(crate) mod log_entry;
pub(crate) mod log_replay;
mod packets;
pub(crate) mod paged_bytes;
pub(crate) mod paged_vec;
pub(crate) mod player_packet;
mod player_slot_control;
pub(crate) mod publish;
mod result;
mod seal;
mod segments;
pub(crate) mod server_entries;
pub(crate) mod session_header;
mod signature_checks;
pub(crate) mod wire;

/// What one record adds beside its own bytes: in the journal its frame and its kind's byte, in
/// the file its kind's byte and the growth of the counts before it, each at most 10 bytes.
const RECORD_SLACK: u64 = 64;
/// The records the session's end may take past the room the last entry leaves, each of at most
/// a record's bytes: the begin of a checkpoint and its record, the seal of the tick before the
/// end, and the result with the revealed seed.
const END_RECORDS: u64 = 4;

/// The entries of a session, in memory, in the order they were logged, and grouped by the tick that
/// was next when each arrived: the players' packets and the server's inputs. The applied tick
/// follows from that group, so a log cannot hold a wrong one. A player's inputs arrive in packets,
/// each signed once over the player's chain head after it, and each server input is signed over its
/// place, so every logged entry is signed. The log follows who controls each player slot, a player,
/// a bot, or none, from the server's inputs, and takes a player's packet only for a player slot the
/// player controls. A checkpoint ends a segment and starts the next, whose seed the sim draws from,
/// and a result ends the session. The server records entries as they arrive; decoding a published
/// log records them again, which checks every chain link and signature, and a verifier then replays
/// the decoded log's ticks through a `LogReplay`.
#[derive(Debug)]
pub struct SessionLog {
    header: SessionHeader,
    /// Present once the segment is published.
    revealed: Option<ServerSeed>,
    checks: SignatureChecks,
    /// The scratch a record's signed message is written into.
    message: Vec<u8>,
    /// The record the log takes now, its kind's byte then its body, encoded once: what its
    /// file's count measures, what a server input's signature covers, and what its journal
    /// frames (08-sessions.md, A record is encoded once).
    record: Vec<u8>,
    /// What the log holds, as it was logged.
    entries: LogEntries,
    /// Who controls each player slot.
    control: PlayerSlotControl,
    /// When each input applies.
    schedule: InputSchedule,
    segments: Segments,
    /// Whether the log went back to a save: a load it took, or one in the journal it was
    /// rebuilt from.
    loaded: bool,
    /// The segment from whose boundary the log holds its entries, once it forgot those before;
    /// none while it holds every entry it took.
    base: Option<u32>,
    /// How the session ended, once it did.
    result: Option<LoggedResult>,
    /// The server inputs logged since the last tick was sealed.
    server_since: u32,
    /// Every change of a player slot's controller, in the order logged, so by tick.
    changes: Vec<PlayerSlotChange>,
    /// The changes of the tick last sealed.
    sealed_changes: Range<usize>,
    /// The bytes `encode` writes now, and the most its file holds.
    room: LogRoom,
    /// The most bytes its journal holds.
    journal_most: u64,
    /// The most bytes one record adds to the file or the journal: the terms' largest record and
    /// `RECORD_SLACK`.
    unit: u64,
    /// The hash of the header's terms.
    session_id: SessionId,
}

/// An input the log applied: its player slot, its stamp, and the tick it took effect in, a
/// server bot's among them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppliedInput {
    pub player_slot: PlayerSlot,
    pub stamp: Tick,
    pub tick: Tick,
}

/// The most bytes a log's file and its journal hold: `MAX_FILE_LEN` and `MAX_JOURNAL_LEN`, which
/// a test lowers.
#[derive(Debug, Clone, Copy)]
struct Bounds {
    file: u64,
    journal: u64,
}

/// Where the past before a checkpoint's boundary is held once its record comes: in a journal, a
/// server's or one the log is rebuilt from, so the log forgets it, or in the log alone, which
/// keeps it (08-sessions.md, The live log is its latest checkpoint's state and the entries
/// since).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Past {
    InJournal,
    InLog,
}

impl Bounds {
    const MAX: Self = Self {
        file: SessionLog::MAX_FILE_LEN as u64,
        journal: SessionLog::MAX_JOURNAL_LEN as u64,
    };
}

impl SessionLog {
    /// The most bytes a log's file holds, which the log refuses an entry past. Its positions,
    /// input indices, payload offsets and the count of entries each tick ends at, are `u32`, and
    /// each input, payload byte and entry takes a byte of the file at least, so every position of
    /// a file within the bound fits. A match of 30 ticks a second that fills it runs for weeks.
    pub const MAX_FILE_LEN: usize = u32::MAX as usize;

    /// The most bytes a log's journal holds, which a restore streams through a buffer of one
    /// record, and which the log refuses an entry past. The journal frames each record and seal,
    /// and keeps what a load dropped, so it grows faster than the file.
    pub const MAX_JOURNAL_LEN: usize = u32::MAX as usize;

    /// A log with nothing recorded; an error when the header starts another count of player slots
    /// than the terms plan, or a player slot otherwise than its plan, when a player's delegation
    /// names another server or session than `header`, whose terms the session id hashes, or the
    /// main key of an earlier player slot's player, when there are more player slots than a `u32`
    /// counts, or when the terms let a journal record hold more than a journal frame takes, so no
    /// entry the log takes later can.
    pub fn new(header: SessionHeader) -> Result<Self, HeaderError> {
        Self::within(header, Bounds::MAX)
    }

    /// A log with nothing recorded, as `new` makes one, whose file and journal hold at most
    /// `bounds`.
    fn within(header: SessionHeader, bounds: Bounds) -> Result<Self, HeaderError> {
        if u32::try_from(header.player_slots.len()).is_err() {
            return Err(HeaderError::TooManyPlayerSlots);
        }
        if header.player_slots.len() != header.terms.player_slots.len() {
            return Err(HeaderError::PlayerSlotCount);
        }
        let largest = header
            .terms
            .largest_record()
            .filter(|&largest| usize::try_from(largest).is_ok_and(|largest| largest <= MAX_RECORD))
            .ok_or(HeaderError::RecordTooLarge)?;
        let session_id = header.terms.session_id();
        let player_slots_len = header.player_slots.len();
        let mut player_slots = Vec::with_capacity(header.player_slots.len());
        let mut entries = LogEntries::default();
        let mut main_keys = Vec::new();
        for ((player_slot, start), &plan) in (0..)
            .zip(&header.player_slots)
            .zip(&header.terms.player_slots)
        {
            let player_slot = PlayerSlot::new(player_slot);
            if start.plan() != plan {
                return Err(HeaderError::PlanMismatch { player_slot });
            }
            let control = match start {
                PlayerSlotStart::Player(delegation) => {
                    delegation
                        .check(&header.terms.server_key, &session_id)
                        .map_err(|error| HeaderError::Scope { player_slot, error })?;
                    if main_keys.contains(delegation.main_key()) {
                        return Err(HeaderError::MainKeyRepeated { player_slot });
                    }
                    main_keys.push(*delegation.main_key());
                    let index = entries.push_delegation((**delegation).clone());
                    Control::Player {
                        delegation: index,
                        chain: InputChain::new(player_slot, delegation.chain_root()),
                    }
                }
                PlayerSlotStart::Bot => Control::Bot,
                PlayerSlotStart::Open => Control::Open,
            };
            player_slots.push(PlayerSlotState::of(control));
        }
        let mut start = file::LOG_TAG.to_vec();
        file::put_header(&header, &mut start);
        Ok(Self {
            entries,
            control: player_slots.into_iter().collect(),
            schedule: InputSchedule::new(player_slots_len, header.terms.inputs),
            segments: Segments::default(),
            loaded: false,
            base: None,
            result: None,
            header,
            revealed: None,
            checks: SignatureChecks::new(),
            message: Vec::new(),
            record: Vec::new(),
            server_since: 0,
            changes: Vec::new(),
            sealed_changes: 0..0,
            room: LogRoom::of_start(len(start.len()), bounds.file),
            journal_most: bounds.journal,
            unit: largest + RECORD_SLACK,
            session_id,
        })
    }

    /// Each input the log applied, in the order of its ticks, from its latest checkpoint on, as a
    /// replay of it seals them.
    pub fn applied_inputs(&self) -> Vec<AppliedInput> {
        let mut inputs = Vec::new();
        let Some(mut replay) = LogReplay::of(self) else {
            return inputs;
        };
        while !replay.is_done(self) {
            let tick = replay.next_tick();
            inputs.extend(replay.seal_tick(self).map(|input| AppliedInput {
                player_slot: input.player_slot,
                stamp: input.stamp,
                tick,
            }));
        }
        inputs
    }

    /// Whether the log may refuse its next entry: its file or `journal`, when its server keeps
    /// one, has no room for one more record of the most bytes and the session's end after it. A
    /// log that refused an entry is full. Its server ends the session at the boundary where it
    /// finds the log full, which the room the log keeps lets it do.
    pub fn is_full(&self, journal: Option<&Journal>) -> bool {
        let growth = Growth {
            file: self.unit,
            journal: self.unit,
        };
        !self.has_room(growth, journal)
    }

    pub const fn header(&self) -> &SessionHeader {
        &self.header
    }

    /// The hash of the header's terms.
    pub const fn session_id(&self) -> SessionId {
        self.session_id
    }

    /// Adds the last segment's server seed, which reveals every earlier one and publishes the
    /// log.
    pub fn reveal_seed(&mut self, server_seed: ServerSeed) {
        assert!(
            server_seed.check(self.segment(), &self.header.terms.seed_commitment),
            "the server reveals the seed it committed to"
        );
        self.set_revealed(server_seed);
    }

    /// Keeps `server_seed` as the revealed seed, which the file then holds in place of none.
    fn set_revealed(&mut self, server_seed: ServerSeed) {
        debug_assert!(self.revealed.is_none(), "the seed is revealed once");
        self.revealed = Some(server_seed);
        self.message.clear();
        put(&mut self.message, &self.revealed);
        self.room.took_seed(len(self.message.len()));
    }

    /// Every segment's server seed, once the log is published.
    pub fn revealed_seeds(&self) -> Option<ServerSeeds> {
        (self.revealed.as_ref()).map(|seed| ServerSeeds::new(self.segment(), seed.clone()))
    }

    /// The last segment, which the next tick runs in.
    pub fn segment(&self) -> u32 {
        self.segments.last()
    }

    /// The checkpoint record of the segment that starts at `tick`, when one does and its record
    /// came.
    pub fn checkpoint_at(&self, tick: Tick) -> Option<&Checkpoint> {
        let segment = self.segments.get(self.segment_starting(tick)?)?;
        segment.checkpoint.as_ref().map(|logged| &logged.record)
    }

    /// The segment that starts at `tick`, its record come or not; none at tick 0, where the
    /// first starts from no checkpoint.
    pub fn segment_starting(&self, tick: Tick) -> Option<u32> {
        self.segments.starting(tick)
    }

    /// Whether the log went back to a save: a load it took, or one in the journal it was rebuilt
    /// from. A player's chain may then stand before what their client holds.
    pub const fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// The checkpoint the log began last and has no record of yet: the one at the boundary
    /// before the next tick, when the log began one there.
    pub fn begun_checkpoint(&self) -> Option<&CheckpointBegun> {
        self.segments.latest_begun()
    }

    /// The checkpoint its file starts at, whose snapshot its replay starts from; none for a log
    /// from tick 0.
    pub fn starts_at(&self) -> Option<&Checkpoint> {
        let first = self.segments.first();
        let start = self.segments.get(first).filter(|_| first > 0)?;
        start.checkpoint.as_ref().map(|logged| &logged.record)
    }

    /// The first segment whose entries the log holds, and the tick it starts at: the first a log
    /// file holds, the base a server's log forgot the past before, or segment 0 at tick 0.
    pub fn first_held(&self) -> HeldStart {
        let segment = self.base.unwrap_or_else(|| self.segments.first());
        let tick = self
            .segments
            .get(segment)
            .map_or(Tick::ZERO, |start| start.tick);
        HeldStart { segment, tick }
    }

    /// The entries of `tick`, in the order logged; none for a tick the log does not hold: one not
    /// sealed yet, or before the segment its entries start at, the first a log file holds or the
    /// base a server's log forgot the past before.
    pub fn tick_entries(&self, tick: Tick) -> Option<impl Iterator<Item = LogEntry<'_>>> {
        if tick < self.first_held().tick || tick >= self.next_tick() {
            return None;
        }
        let entries = &self.entries;
        let range = entries.tick_range(tick);
        Some(
            entries
                .entries(range)
                .map(move |entry| LogEntry::of(entries, entry)),
        )
    }

    /// The entries logged since the last tick was sealed, in the order logged, which the next
    /// tick takes.
    pub fn open_entries(&self) -> impl Iterator<Item = LogEntry<'_>> {
        let entries = &self.entries;
        entries
            .entries(entries.sealed_end()..entries.len())
            .map(move |entry| LogEntry::of(entries, entry))
    }

    /// Every checkpoint record it holds, by segment.
    pub fn checkpoints(&self) -> impl Iterator<Item = &Checkpoint> {
        self.segments.checkpoints().map(|logged| &logged.record)
    }

    /// How the session ended, once it did.
    pub fn result(&self) -> Option<&SessionResult> {
        self.result.as_ref().map(|logged| &logged.result)
    }

    /// The tick that the entries recorded now arrive before.
    pub fn next_tick(&self) -> Tick {
        self.entries.next_tick()
    }

    /// Where the next server input stands: before the next tick, after the server inputs logged
    /// there so far.
    pub fn next_place(&self) -> InputPlace {
        InputPlace {
            tick: self.next_tick(),
            index: self.server_since,
        }
    }

    /// The last stamp of the inputs `player_slot`'s player sent since it joined, below which the
    /// log refuses the next; none before its first, or for a player slot the session does not have.
    pub fn last_stamp(&self, player_slot: PlayerSlot) -> Option<Tick> {
        self.control.last_stamp(player_slot)
    }

    /// Who controls `player_slot` now; none for a player slot the session does not have.
    pub fn controller(&self, player_slot: PlayerSlot) -> Option<Controller<'_>> {
        self.control.controller(player_slot, &self.entries)
    }

    /// The main key of the player who left `player_slot` last, while no player took it since.
    pub fn leaver(&self, player_slot: PlayerSlot) -> Option<MainKey> {
        self.control.leaver(player_slot)
    }

    /// How many player slots the session has.
    pub fn player_slot_count(&self) -> u32 {
        offset(self.control.len())
    }

    /// The player slots a player controls now, in order.
    pub fn played_player_slots(&self) -> impl Iterator<Item = PlayerSlot> {
        self.control.played_player_slots()
    }

    /// Every change of a player slot's controller logged so far, in the order logged.
    pub fn changes(&self) -> &[PlayerSlotChange] {
        &self.changes
    }

    /// The changes of a player slot's controller that apply in the tick last sealed.
    pub fn sealed_changes(&self) -> &[PlayerSlotChange] {
        &self.changes[self.sealed_changes.clone()]
    }

    /// Checks that `server` holds the terms' server key, which signs what the server logs.
    fn debug_server(&self, server: &Signer) {
        debug_assert_eq!(
            server.public_key(),
            self.header.terms.server_key,
            "the server signs with the terms' server key"
        );
    }

    /// Whether the log holds every entry it took: it forgot none, as a log with no journal.
    pub(super) const fn holds_all(&self) -> bool {
        self.base.is_none()
    }

    /// The segment from whose boundary the log holds its entries, once it forgot those before.
    pub(super) const fn base(&self) -> Option<u32> {
        self.base
    }

    /// Frames the record the log wrote last into `journal`, when its server keeps one.
    fn journal_record(&self, journal: Option<&mut Journal>) {
        if let Some(journal) = journal {
            journal.append(&self.record);
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::server_input::ServerInput;
    use crate::session_log::SessionLog;

    impl SessionLog {
        /// Every server input logged so far, in the order logged.
        pub fn server_inputs(&self) -> impl Iterator<Item = ServerInput<'_>> {
            self.entries
                .servers()
                .map(|logged| self.entries.server_input(logged.served))
        }

        /// Bounds the log's file to what it holds, `room` bytes, at most a byte less than a
        /// record of the most bytes, and the room the session's end takes: the log is full, as a
        /// session of weeks leaves it, and takes an entry only of `room` bytes or fewer.
        pub fn fill(&mut self, room: u64) {
            let most = self.room.file_len() + room.min(self.unit - 1) + self.kept();
            self.room.bound(most);
            debug_assert!(self.is_full(None), "the log is full");
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod bench;

#[cfg(test)]
mod tests;
