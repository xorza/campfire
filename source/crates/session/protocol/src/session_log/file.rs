//! The log's file: its encode, and the decode that records each entry again.

use std::ops::Range;

use campfire_codec::BinaryError;
use campfire_common::{PlayerSlot, Tick};

use serde::{Deserialize, Serialize};

use crate::bytes::Bytes;
use crate::checkpoint::Checkpoint;
use crate::checkpoint::error::CheckpointDecodeError;
use crate::delegation::Delegation;
use crate::player_slot_plan::PlayerSlotPlan;
use crate::player_slot_start::PlayerSlotStart;
use crate::seed_chain::segment_count::SegmentCount;
use crate::server_input::ServerInput;
use crate::server_input::error::ServerInputDecodeError;
use crate::server_seed::ServerSeed;
use crate::session_log::applied::Applied;
use crate::session_log::error::{CheckpointError, HeaderError, LogError};
use crate::session_log::journal::{Journal, journal_frames};
use crate::session_log::log_entries::Entry;
use crate::session_log::player_packet::PlayerPacket;
use crate::session_log::segments::LoggedCheckpoint;
use crate::session_log::session_header::SessionHeader;
use crate::session_log::wire::{len, offset, put, take, varint_len};
use crate::session_log::{Bounds, END_RECORDS, Past, SessionLog};
use crate::session_result::SessionResult;
use crate::session_terms::SessionTerms;
use crate::signature::Signature;

/// The bytes the log's file holds as `encode` writes them now, and the most it may hold: one
/// step for each element of the file's layout, beside the function that writes it, so the count
/// is the file's at every step, which `encode` checks in a debug build, and no step leaves the
/// file past its bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct LogRoom {
    file_len: u64,
    most: u64,
}

/// The bytes a file holds at least after its last tick, which its decode reads last: the count
/// of the entries since, of one byte or more, and the bytes of no seed and no result.
const OPEN_END: usize = 3;

/// Starts every log file and states its protocol version, so other bytes are refused at once.
pub(super) const LOG_TAG: &[u8] = b"campfire/session-log/v13";
/// The bytes that start a player's packet and a server input in the file.
pub(super) const PACKET_ENTRY: u8 = 0;
pub(super) const SERVER_ENTRY: u8 = 1;

impl LogRoom {
    /// The room of a log that took nothing, whose tag and header take `start_len` bytes: those,
    /// then a byte each for the first segment's number, 0, one segment, of no tick, no entry
    /// since, and neither the seed nor the result.
    pub(super) fn of_start(start_len: u64, most: u64) -> Self {
        let mut room = Self { file_len: 0, most };
        room.grow(Self::start_len(start_len));
        room
    }

    /// The bytes of the file of a log that took nothing, whose tag and header take `start_len`.
    const fn start_len(start_len: u64) -> u64 {
        start_len + 3 + OPEN_END as u64
    }

    pub(super) const fn file_len(self) -> u64 {
        self.file_len
    }

    pub(super) const fn most(self) -> u64 {
        self.most
    }

    /// What an entry of a record of `record_len` bytes, its kind's byte among them, adds, the
    /// log holding `since_sealed` entries since its last tick: its record, and the growth of
    /// their count.
    pub(super) const fn entry_len(record_len: u64, since_sealed: u32) -> u64 {
        let since = since_sealed as u64;
        record_len + varint_len(since + 1) - varint_len(since)
    }

    /// An entry of `entry_len` bytes, as `entry_len` counts them.
    pub(super) fn took_entry(&mut self, entry_len: u64) {
        self.grow(entry_len);
    }

    /// A sealed tick, the segment holding `ticks_of_segment` before it: the growth of its count
    /// of ticks, and the byte of the next tick's count of entries, 0.
    pub(super) fn took_tick(&mut self, ticks_of_segment: u64) {
        self.grow(varint_len(ticks_of_segment + 1) - varint_len(ticks_of_segment) + 1);
    }

    /// A segment begun, the file holding `segments` before it: the growth of their count, and
    /// the byte of the new one's count of ticks, 0.
    pub(super) fn began_segment(&mut self, segments: u32) {
        let segments = u64::from(segments);
        self.grow(varint_len(segments + 1) - varint_len(segments) + 1);
    }

    /// A checkpoint's record of `record_len` bytes, its kind's byte among them, which the file
    /// leaves out; the bytes it adds.
    pub(super) fn took_checkpoint(&mut self, record_len: u64) -> u64 {
        self.grow(record_len - 1);
        record_len - 1
    }

    /// The result's record of `record_len` bytes, its kind's byte among them: the file's option
    /// of the result takes the record's body in place of its none's byte.
    pub(super) fn took_result(&mut self, record_len: u64) {
        self.grow(record_len - 1);
    }

    /// The revealed seed, its option `seed_len` bytes, in place of its none's byte.
    pub(super) fn took_seed(&mut self, seed_len: u64) {
        self.grow(seed_len - 1);
    }

    /// The start of a log's file at the checkpoint of `segment`, whose record is `record_len`
    /// bytes, its kind's byte among them, which the file leaves out: the first segment's number
    /// in place of 0, then the record.
    pub(super) fn started_at(&mut self, segment: u32, record_len: u64) {
        self.grow(varint_len(u64::from(segment)) - varint_len(0) + record_len - 1);
    }

    /// Bounds the file to `most` bytes, which it holds no more than, as a test fills a log.
    #[cfg(feature = "internals")]
    pub(super) fn bound(&mut self, most: u64) {
        assert!(self.file_len <= most, "a bound holds the file");
        self.most = most;
    }

    /// Goes back to the `file_len` bytes the file held at a boundary, as a load does.
    pub(super) fn back_to(&mut self, file_len: u64) {
        assert!(file_len <= self.file_len, "a load takes no byte");
        self.file_len = file_len;
    }

    /// Adds `bytes`, which the file has room for: an entry is refused for no room before it is
    /// taken, the session's end has the room the log keeps for it, and a decode holds its bytes
    /// within the bound before it counts them.
    fn grow(&mut self, bytes: u64) {
        self.file_len += bytes;
        assert!(
            self.file_len <= self.most,
            "the file stays within its bound"
        );
    }
}

/// The bytes a record adds to the log's file and to its journal.
#[derive(Debug, Clone, Copy)]
pub(super) struct Growth {
    pub(super) file: u64,
    pub(super) journal: u64,
}

/// The result and the server's signature over it, as the file holds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct LoggedResult {
    pub(super) result: SessionResult,
    pub(super) signature: Signature,
}

/// An error unless `rest`, what a decode has left to read, holds `bytes` bytes at least, which
/// the file holds after the element read last: a file cut short there is refused before the log
/// counts the bytes it lacks.
const fn holds(rest: &[u8], bytes: usize) -> Result<(), LogError> {
    if rest.len() < bytes {
        return Err(LogError::Truncated);
    }
    Ok(())
}

impl SessionLog {
    /// Whether the file and `journal` take `growth` and keep the room the session's end takes
    /// after it, as `kept` counts it. A decode of the file, which records a checkpoint's record as
    /// its segment starts, then takes every entry the log took.
    pub(super) fn has_room(&self, growth: Growth, journal: Option<&Journal>) -> bool {
        let kept = self.kept();
        let fits = |len: u64, more: u64, bound: u64| {
            len.checked_add(more)
                .and_then(|len| len.checked_add(kept))
                .is_some_and(|len| len <= bound)
        };
        fits(self.room.file_len(), growth.file, self.room.most())
            && journal
                .is_none_or(|journal| fits(journal.file_len(), growth.journal, self.journal_most))
    }

    /// The bytes the session's end may still take: `END_RECORDS` records, and the record of each
    /// checkpoint begun that has none yet.
    pub(super) fn kept(&self) -> u64 {
        self.unit * (END_RECORDS + len(self.segments.begun_count()))
    }

    /// What the entry `record` holds adds: to the file, its kind's byte, its body, and the
    /// growth of the count of the entries since the last tick; to the journal, its frame and its
    /// record.
    pub(super) fn entry_growth(&self) -> Growth {
        let record = len(self.record.len());
        Growth {
            file: LogRoom::entry_len(record, self.entries.since_sealed()),
            journal: len(journal_frames::FRAME_OVERHEAD) + record,
        }
    }

    /// Notes the entry the log took last, of `growth`, in the file's length, and frames its
    /// record into `journal`, when its server keeps one.
    pub(super) fn took_entry(&mut self, growth: Growth, journal: Option<&mut Journal>) {
        self.room.took_entry(growth.file);
        if let Some(journal) = journal {
            let before = journal.file_len();
            journal.append(&self.record);
            debug_assert_eq!(
                journal.file_len(),
                before + growth.journal,
                "an entry's record adds what the log counted"
            );
        }
    }
}

impl SessionLog {
    /// Writes the log file into `out`, which is cleared first, from the log's first segment: 0,
    /// or the checkpoint its file started at (05-protocol-spec.md, File).
    pub fn encode(&self, out: &mut Vec<u8>) {
        debug_assert!(
            self.base().is_none_or(|base| base == self.segments.first()),
            "a log is written whole only while it forgot nothing its file holds"
        );
        self.encode_from(self.segments.first(), out);
        debug_assert_eq!(
            len(out.len()),
            self.room.file_len(),
            "the log counts its file's bytes"
        );
    }

    /// Writes into `out`, which is cleared first, the log file that starts at the checkpoint of
    /// `segment`, a segment the log holds the entries of: the file a host keeps once it prunes
    /// the segments before, whose replay starts from that checkpoint's snapshot
    /// (08-sessions.md, A log file may start at a checkpoint).
    pub fn encode_from(&self, segment: u32, out: &mut Vec<u8>) {
        assert!(
            self.segments.begun_count() == 0,
            "a log is written once every checkpoint it began has its record"
        );
        let start = self
            .segments
            .get(segment)
            .expect("a log writes a file from a segment it holds");
        assert!(
            self.base().is_none_or(|base| base <= segment),
            "a log writes a file from a segment whose entries it holds"
        );
        let entries = start
            .tick
            .get()
            .checked_sub(1)
            .map_or(0, |before| self.entries.tick_end(Tick::new(before)));
        let entries = self.put_segments(out, segment, entries);
        self.put_entries(out, entries..self.entries.len());
        put(out, &self.revealed);
        put(out, &self.result);
    }

    /// Writes into `out`, which is cleared first, the tag, the header, and the segments from
    /// `first` on, whose entries start at `start`; where the entries of the ticks written end.
    fn put_segments(&self, out: &mut Vec<u8>, first: u32, mut start: u32) -> u32 {
        out.clear();
        out.extend_from_slice(LOG_TAG);
        put_header(&self.header, out);
        put(out, &first);
        put(out, &(self.segments.last() - first + 1));
        let next = self.next_tick();
        let mut written = self.segments.since(first).peekable();
        while let Some((_, segment)) = written.next() {
            if let Some(logged) = &segment.checkpoint {
                logged.record.encode(out);
                put(out, &logged.signature);
            }
            let end = written.peek().map_or(next, |(_, after)| after.tick);
            put(out, &(end.get() - segment.tick.get()));
            for tick in segment.tick.get()..end.get() {
                let tick_end = self.entries.tick_end(Tick::new(tick));
                self.put_entries(out, start..tick_end);
                start = tick_end;
            }
        }
        start
    }

    /// Decodes a log file. Its entries are recorded again, which checks every chain link and
    /// signature, and only the bytes `encode` gives for the decoded log are accepted, so a log has
    /// one file.
    pub fn decode(bytes: &[u8]) -> Result<Self, LogError> {
        Self::decode_within(bytes, Bounds::MAX)
    }

    /// Decodes a log file as `decode` does, the log's file and journal held within `bounds`,
    /// which bytes past the file's are refused for before any is read. Each value it takes is
    /// canonical postcard, and each count is the count of what follows, so the bytes `encode`
    /// gives for the decoded log are the file's, which a debug build checks.
    pub(super) fn decode_within(bytes: &[u8], bounds: Bounds) -> Result<Self, LogError> {
        if len(bytes.len()) > bounds.file {
            return Err(LogError::PastFileBound);
        }
        let mut rest = bytes.strip_prefix(LOG_TAG).ok_or(LogError::NotLog)?;
        let header = take_header(&mut rest)?;
        // A log that took nothing holds its tag, its header and six bytes more, so bytes within
        // the bound that those would pass are cut short of them.
        if LogRoom::start_len(len(bytes.len() - rest.len())) > bounds.file {
            return Err(LogError::Truncated);
        }
        let mut log = Self::within(header, bounds).map_err(LogError::Header)?;
        let mut applied = Vec::new();
        let first: u32 = take(&mut rest)?;
        let segments: u32 = take(&mut rest)?;
        let last = segments
            .checked_sub(1)
            .and_then(|more| first.checked_add(more))
            .ok_or(LogError::NoSegment)?;
        if last >= SegmentCount::MAX.get() {
            return Err(LogError::PastLastSegment { segment: last });
        }
        for segment in first..=last {
            match segment {
                0 => {}
                _ if segment == first => log.start_at(&mut rest, segment)?,
                _ => log.record_checkpoint_at(&mut rest, segment)?,
            }
            let ticks: u64 = take(&mut rest)?;
            for _ in 0..ticks {
                log.record_logged(&mut rest, &mut applied)?;
                holds(rest, OPEN_END)?;
                drop(log.seal_tick(None));
            }
        }
        log.record_logged(&mut rest, &mut applied)?;
        if let Some(server_seed) = take::<Option<ServerSeed>>(&mut rest)? {
            if !server_seed.check(log.segment(), &log.header.terms.seed_commitment) {
                return Err(LogError::WrongSeed);
            }
            // The result's option.
            holds(rest, 1)?;
            log.set_revealed(server_seed);
        }
        if let Some(LoggedResult { result, signature }) = take(&mut rest)? {
            log.record_result(result, &signature, None)
                .map_err(LogError::Result)?;
        }
        if !rest.is_empty() {
            return Err(LogError::Trailing);
        }
        if cfg!(debug_assertions) {
            let mut canonical = Vec::with_capacity(bytes.len());
            log.encode(&mut canonical);
            assert!(
                canonical == bytes,
                "a file that decodes is the file its log encodes"
            );
        }
        Ok(log)
    }

    /// Writes the entries at `entries` of the log's.
    fn put_entries(&self, out: &mut Vec<u8>, entries: Range<u32>) {
        put(out, &(entries.end - entries.start));
        for entry in self.entries.entries(entries) {
            match entry {
                Entry::Packet(index) => {
                    put(out, &PACKET_ENTRY);
                    self.put_packet(out, index);
                }
                Entry::Server(index) => {
                    put(out, &SERVER_ENTRY);
                    self.put_server(out, index);
                }
            }
        }
    }

    /// Writes the packet `index`, as `write_packet` does.
    pub(super) fn put_packet(&self, out: &mut Vec<u8>, index: u32) {
        let packet = self.entries.packet(index);
        let player_slot = self.entries.input(packet.inputs.start).player_slot;
        let inputs = packet.inputs.clone().map(|index| {
            let input = self.entries.input(index);
            (input.stamp, input.payload)
        });
        let written = PlayerPacket {
            player_slot,
            inputs,
            signature: &packet.signature,
        };
        write_packet(out, written);
    }

    /// Writes the server input `index` and its signature.
    pub(super) fn put_server(&self, out: &mut Vec<u8>, index: u32) {
        let logged = self.entries.server(index);
        self.entries.server_input(logged.served).encode(out);
        put(out, &logged.signature);
    }

    /// Records the entries `put_entries` wrote at the front of `rest` before the next tick, with
    /// `applied` as scratch.
    fn record_logged(
        &mut self,
        rest: &mut &[u8],
        applied: &mut Vec<Applied>,
    ) -> Result<(), LogError> {
        let entries: u32 = take(rest)?;
        for _ in 0..entries {
            match take::<u8>(rest)? {
                PACKET_ENTRY => self.record_packet(rest, applied)?,
                SERVER_ENTRY => self.record_server_input(rest)?,
                _ => return Err(LogError::UnknownEntry),
            }
        }
        Ok(())
    }

    /// Records the packet `put_packet` wrote at the front of `rest`, with `applied` as scratch.
    pub(super) fn record_packet(
        &mut self,
        rest: &mut &[u8],
        applied: &mut Vec<Applied>,
    ) -> Result<(), LogError> {
        let tick = self.next_tick();
        let player_slot = PlayerSlot::new(take(rest)?);
        let count: u32 = take(rest)?;
        let start = *rest;
        // Each input decodes once here, so the passes of the record decode it again infallibly.
        for _ in 0..count {
            let _ = take::<Tick>(rest)?;
            let _ = take::<&[u8]>(rest)?;
        }
        let inputs = PacketInputs { rest: start, count };
        let signature = take(rest)?;
        let packet = PlayerPacket {
            player_slot,
            inputs,
            signature: &signature,
        };
        self.record(packet, applied, None)
            .map_err(|error| LogError::Input { tick, error })
    }

    /// Records the server input `put_server` wrote at the front of `rest`.
    pub(super) fn record_server_input(&mut self, rest: &mut &[u8]) -> Result<(), LogError> {
        let tick = self.next_tick();
        let taken = ServerInput::take(rest).map_err(|error| match error {
            ServerInputDecodeError::Malformed(BinaryError::Truncated) => LogError::Truncated,
            error => LogError::ServerDecode { tick, error },
        })?;
        *rest = taken.rest;
        let signature = take(rest)?;
        self.record_server(taken.value, &signature, None)
            .map_err(|error| LogError::Server { tick, error })
    }

    /// Starts the log at the checkpoint of segment `segment`, its file's first, whose record
    /// `encode` wrote at the front of `rest`, with its signature.
    fn start_at(&mut self, rest: &mut &[u8], segment: u32) -> Result<(), LogError> {
        let LoggedCheckpoint { record, signature } = Self::take_logged(rest, segment)?;
        // The segment's count of ticks.
        holds(rest, 1 + OPEN_END)?;
        if record.segment != segment {
            return Err(LogError::Checkpoint {
                segment,
                error: CheckpointError::Segment,
            });
        }
        self.start_at_checkpoint(record, &signature)
            .map_err(|error| LogError::Checkpoint { segment, error })
    }

    /// Begins the checkpoint of segment `segment`, and records its record that `encode` wrote at
    /// the front of `rest`, with its signature.
    fn record_checkpoint_at(&mut self, rest: &mut &[u8], segment: u32) -> Result<(), LogError> {
        let LoggedCheckpoint { record, signature } = Self::take_logged(rest, segment)?;
        // The segment's count of ticks.
        holds(rest, 1 + OPEN_END)?;
        self.begin_checkpoint(None)
            .map_err(|error| LogError::Checkpoint { segment, error })?;
        self.record_checkpoint(record, &signature, None, Past::InLog)
            .map_err(|error| LogError::Checkpoint { segment, error })
    }

    /// Records the record of the checkpoint begun, of segment `segment`, that `encode` wrote at
    /// the front of `rest`, with its signature, the past before its boundary held where `past`
    /// says.
    pub(super) fn record_done(
        &mut self,
        rest: &mut &[u8],
        segment: u32,
        past: Past,
    ) -> Result<(), LogError> {
        let LoggedCheckpoint { record, signature } = Self::take_logged(rest, segment)?;
        self.record_checkpoint(record, &signature, None, past)
            .map_err(|error| LogError::Checkpoint { segment, error })
    }

    /// Reads the record of the checkpoint of segment `segment` and its signature off the front
    /// of `rest`, as `encode` wrote them.
    fn take_logged(rest: &mut &[u8], segment: u32) -> Result<LoggedCheckpoint, LogError> {
        let taken = Checkpoint::take(rest).map_err(|error| match error {
            CheckpointDecodeError::Malformed(BinaryError::Truncated) => LogError::Truncated,
            error => LogError::CheckpointDecode { segment, error },
        })?;
        *rest = taken.rest;
        Ok(LoggedCheckpoint {
            record: taken.value,
            signature: take(rest)?,
        })
    }
}

/// The inputs of a packet's record, each decoded from its bytes as a pass reads it: the record
/// keeps no list of them, so a journal's records stream through a buffer of one.
#[derive(Debug, Clone)]
struct PacketInputs<'a> {
    rest: &'a [u8],
    count: u32,
}

impl<'a> Iterator for PacketInputs<'a> {
    type Item = (Tick, &'a [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        self.count = self.count.checked_sub(1)?;
        let decoded = "a packet's inputs decoded whole as its record was read";
        let stamp = take(&mut self.rest).expect(decoded);
        let payload = take(&mut self.rest).expect(decoded);
        Some((stamp, payload))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let count = usize::try_from(self.count).expect("u32 fits usize");
        (count, Some(count))
    }
}

impl ExactSizeIterator for PacketInputs<'_> {}

/// Writes `packet`: its `u32` player slot, its inputs as a `u32` count and each input's stamp and
/// payload bytes, and its signature.
pub(super) fn write_packet<'a>(
    out: &mut Vec<u8>,
    packet: PlayerPacket<'_, impl Iterator<Item = (Tick, &'a [u8])> + Clone>,
) {
    let count = u32::try_from(packet.inputs.clone().count()).expect("a packet's inputs fit u32");
    put(out, &packet.player_slot.get());
    put(out, &count);
    for (stamp, payload) in packet.inputs {
        put(out, &stamp);
        put(out, &Bytes(payload));
    }
    put(out, packet.signature);
}

/// Writes `header`: its terms, the count of its player slots, and each one's plan, a player's
/// with its delegation.
pub(super) fn put_header(header: &SessionHeader, out: &mut Vec<u8>) {
    put(out, &header.terms);
    put(out, &offset(header.player_slots.len()));
    for start in &header.player_slots {
        put(out, &start.plan().code());
        if let PlayerSlotStart::Player(delegation) = start {
            put(out, delegation.json());
        }
    }
}

/// Reads the header `put_header` wrote, checking each delegation.
pub(super) fn take_header(rest: &mut &[u8]) -> Result<SessionHeader, LogError> {
    let terms: SessionTerms = take(rest)?;
    let count: u32 = take(rest)?;
    let mut player_slots = Vec::new();
    for player_slot in 0..count {
        let plan = PlayerSlotPlan::try_from(take::<u8>(rest)?).map_err(|_| {
            LogError::Header(HeaderError::UnknownStart {
                player_slot: PlayerSlot::new(player_slot),
            })
        })?;
        let start = match plan {
            PlayerSlotPlan::Player => {
                let json = take(rest)?;
                let delegation = Delegation::parse(json).map_err(|error| {
                    LogError::Header(HeaderError::Delegation {
                        player_slot: PlayerSlot::new(player_slot),
                        error,
                    })
                })?;
                PlayerSlotStart::player(delegation)
            }
            PlayerSlotPlan::Bot => PlayerSlotStart::Bot,
            PlayerSlotPlan::Open => PlayerSlotStart::Open,
        };
        player_slots.push(start);
    }
    Ok(SessionHeader {
        terms,
        player_slots,
    })
}
