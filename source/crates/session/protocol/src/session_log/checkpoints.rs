//! The checkpoints a log takes, and a load back to one.

use campfire_common::Tick;

use crate::checkpoint::Checkpoint;
use crate::checkpoint::checkpoint_begun::CheckpointBegun;
use crate::session_log::error::{CheckpointError, LogLoadError};
use crate::session_log::file::Growth;
use crate::session_log::journal::Journal;
use crate::session_log::journal::journal_frames;
use crate::session_log::segments::{Boundary, LoggedCheckpoint};
use crate::session_log::wire::{len, varint_len};
use crate::session_log::{Past, SessionLog, journal_records};
use crate::signature::Signature;
use crate::signed::InSession;
use crate::signer::Signer;

impl SessionLog {
    /// Ends the last segment at the boundary before the next tick, and starts the next there, as a
    /// checkpoint begins: from then on the sim draws from the new segment's seed. Its record, which
    /// the server signs once its snapshot is written, comes later by `record_checkpoint`, after the
    /// records of the checkpoints begun before it. The last segment must hold a tick. The segment,
    /// the tick, and the log's own state there, which the record must carry. A checkpoint comes at
    /// a tick boundary, before any entry of the tick after it.
    pub fn begin_checkpoint(
        &mut self,
        journal: Option<&mut Journal>,
    ) -> Result<CheckpointBegun, CheckpointError> {
        assert!(
            self.result.is_none(),
            "a session that ended takes no checkpoint"
        );
        assert!(
            self.is_at_boundary(),
            "a checkpoint comes before any entry of its first tick"
        );
        let tick = self.next_tick();
        if self.segments.last_start().tick == tick {
            return Err(CheckpointError::Empty);
        }
        let number = self.segments.next();
        self.room.began_segment(number - self.segments.first());
        let begun = CheckpointBegun {
            segment: number,
            tick,
            carry: self.carry(),
        };
        let boundary = Boundary {
            entries: self.entries.at(),
            head_signers: self
                .control
                .iter()
                .map(|player_slot| player_slot.head_signer)
                .collect(),
            pending: self.schedule.pending().into_iter().copied().collect(),
            file_len: self.room.file_len(),
        };
        self.segments.begin(begun.clone(), boundary);
        self.record.clear();
        journal_records::write_begun(&mut self.record, number, tick);
        self.journal_record(journal);
        Ok(begun)
    }

    /// Logs `record`, which the server key's `signature` signs, as the record of the oldest
    /// checkpoint begun, the past before its boundary held where `past` says.
    pub(super) fn record_checkpoint(
        &mut self,
        record: Checkpoint,
        signature: &Signature,
        journal: Option<&mut Journal>,
        past: Past,
    ) -> Result<(), CheckpointError> {
        self.segments
            .oldest_begun()
            .ok_or(CheckpointError::NotBegun)?;
        let server_key = &self.header.terms.server_key;
        let id = self.session_id;
        let signed = InSession {
            session_id: id,
            record: &record,
        };
        let server_key = *server_key;
        if !self.checks.verifies(signature, &server_key, &signed) {
            return Err(CheckpointError::BadSignature);
        }
        self.take_checkpoint(record, signature, journal, past)
    }

    /// Logs `record` as `record_checkpoint` does, signed here by `server`, of the terms' server
    /// key, whose signature over the record the log made needs no check.
    pub fn serve_checkpoint(
        &mut self,
        record: Checkpoint,
        server: &Signer,
        journal: Option<&mut Journal>,
    ) -> Result<(), CheckpointError> {
        self.debug_server(server);
        let signature = server.sign_with(
            &InSession {
                session_id: self.session_id,
                record: &record,
            },
            &mut self.message,
        );
        let past = if journal.is_some() {
            Past::InJournal
        } else {
            Past::InLog
        };
        self.take_checkpoint(record, &signature, journal, past)
    }

    /// Logs `record`, whose `signature` is the server's, as the record of the oldest checkpoint
    /// begun, the past before its boundary held where `past` says.
    fn take_checkpoint(
        &mut self,
        record: Checkpoint,
        signature: &Signature,
        journal: Option<&mut Journal>,
        past: Past,
    ) -> Result<(), CheckpointError> {
        let begun = self
            .segments
            .oldest_begun()
            .ok_or(CheckpointError::NotBegun)?;
        if record.segment != begun.segment {
            return Err(CheckpointError::Segment);
        }
        if record.tick != begun.tick {
            return Err(CheckpointError::Tick);
        }
        if record.carry != begun.carry {
            return Err(CheckpointError::Carry);
        }
        let logged = LoggedCheckpoint {
            record,
            signature: *signature,
        };
        self.record.clear();
        logged.write(&mut self.record);
        let bytes = self.room.took_checkpoint(len(self.record.len()));
        self.journal_record(journal);
        let segment = self.segments.record(logged, bytes);
        if past == Past::InJournal {
            self.forget_before(segment);
        }
        Ok(())
    }

    /// Goes back to the boundary where segment `segment` starts, its checkpoint's, as a load of
    /// that save does: the log becomes what it held there, from the checkpoint's carry and the
    /// log's own state at the boundary, its segments after that one and every entry logged after
    /// the boundary dropped, and the segment goes on from its checkpoint, with its seed
    /// (08-sessions.md, What reads the past reads the carry). `journal` logs the load, so a log
    /// rebuilt from it is the log loaded, and forgets where each chain stood durably. An error
    /// when the log holds no checkpoint that starts the segment, as one before the base of a log
    /// whose journal holds what came before, and when `journal` has no room for the load's
    /// record.
    pub fn load(
        &mut self,
        segment: u32,
        journal: Option<&mut Journal>,
    ) -> Result<(), LogLoadError> {
        let start = self.segments.get(segment);
        let saved =
            start.and_then(|start| Some((start.checkpoint.as_ref()?, start.boundary.as_ref()?)));
        let Some((logged, boundary)) = saved else {
            return Err(LogLoadError::NoCheckpoint);
        };
        let record = Growth {
            file: 0,
            journal: len(journal_frames::FRAME_OVERHEAD) + 1 + varint_len(u64::from(segment)),
        };
        if !self.has_room(record, journal.as_deref()) {
            return Err(LogLoadError::LogFull);
        }
        debug_assert!(
            self.revealed.is_none() && self.result.is_none(),
            "a session that ended loads nothing"
        );
        let tick = logged.record.tick;
        let carry = self
            .check_carry(&logged.record)
            .expect("a log's own checkpoint carries its state");
        let boundary = boundary.clone();
        self.entries.truncate(boundary.entries);
        self.segments.truncate_after(segment);
        self.take_carry(carry, boundary.head_signers);
        self.changes.retain(|change| change.tick < tick);
        let sealed = tick.get().checked_sub(1).map(Tick::new);
        let first = self
            .changes
            .partition_point(|change| sealed.is_none_or(|sealed| change.tick < sealed));
        self.sealed_changes = first..self.changes.len();
        self.room.back_to(boundary.file_len);
        self.server_since = 0;
        self.loaded = true;
        if self.base.is_some() {
            self.base = Some(segment);
        }
        self.record.clear();
        journal_records::write_loaded(&mut self.record, segment);
        if let Some(journal) = journal {
            journal.append(&self.record);
            journal.durable_mut().clear();
        }
        Ok(())
    }

    /// Forgets what the log took before the boundary where segment `segment` starts, which a
    /// server's journal holds: its entries, its ticks' ends, and its inputs but those still to
    /// apply (08-sessions.md, The live log is its latest checkpoint's state and the entries
    /// since).
    fn forget_before(&mut self, segment: u32) {
        let held = self
            .segments
            .get(segment)
            .and_then(|start| start.boundary.as_ref())
            .expect("a segment begun has its boundary");
        let boundary = held.entries;
        let pending = held.pending.iter().map(|due| due.index);
        let earliest = pending.chain(self.schedule.earliest_index()).min();
        let inputs = earliest.map_or(boundary.inputs, |earliest| earliest.min(boundary.inputs));
        self.entries.forget_before(boundary, inputs);
        self.segments.forget_before(segment);
        self.base = Some(segment);
    }
}
