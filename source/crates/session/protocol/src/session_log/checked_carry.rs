use std::iter;

use campfire_common::{PlayerSlot, Tick};

use crate::checkpoint::Checkpoint;
use crate::checkpoint::log_carry::{CarriedInput, CarriedPlayerSlot, LogCarry};
use crate::control::Control;
use crate::input_seq::InputSeq;
use crate::main_key::MainKey;
use crate::player_input::PlayerInput;
use crate::session_id::SessionId;
use crate::session_log::SessionLog;
use crate::session_log::error::{CarryFlaw, CheckpointError};
use crate::session_log::input_schedule::{InputOrder, InputSchedule};
use crate::session_log::player_slot_control::PlayerSlotState;
use crate::session_log::segments::{Boundary, LoggedCheckpoint, SegmentStart, Segments};
use crate::session_log::wire::len;
use crate::session_terms::SessionTerms;
use crate::signature::Signature;
use crate::signed::InSession;
use crate::stamp_count::StampCount;

/// A checkpoint's carry that holds a state a log holds at the checkpoint's boundary, the one shape
/// a log takes a carry in: each player slot's chain is its own and counts its player's stamps, each
/// count is within what the boundary's ticks hold, each player's main key controls one player slot,
/// and each input still to apply is of a player slot, due from the boundary on and within the max
/// input lead past it, in the order it applies, and within the session's input rules.
#[derive(Debug)]
pub(super) struct CheckedCarry(LogCarry);

/// What a carry is checked against: the log's session and the count of its player slots.
#[derive(Debug, Clone, Copy)]
pub(super) struct CarryCx<'a> {
    pub(super) terms: &'a SessionTerms,
    pub(super) session_id: &'a SessionId,
    pub(super) player_slots: usize,
}

impl CheckedCarry {
    /// The carry of `record`, once it holds a state a log holds at the record's boundary.
    pub(super) fn new(record: &Checkpoint, cx: CarryCx<'_>) -> Result<Self, CarryFlaw> {
        let carry = &record.carry;
        if carry.player_slots.len() != cx.player_slots {
            return Err(CarryFlaw::PlayerSlots);
        }
        let rules = cx.terms.inputs;
        for (player_slot, carried) in (0..).map(PlayerSlot::new).zip(&carry.player_slots) {
            Self::check_player_slot(player_slot, carried, record, &cx)?;
            let held_twice = carry.player_slots[..player_slot.index()]
                .iter()
                .filter_map(|other| main_key(other))
                .any(|other| main_key(carried) == Some(other));
            if held_twice {
                return Err(CarryFlaw::MainKeyHeld(player_slot));
            }
        }
        let mut run = 0;
        for (at, input) in carry.pending.iter().enumerate() {
            let before = at.checked_sub(1).map(|before| &carry.pending[before]);
            let same = before.is_some_and(|before| {
                (before.tick, before.player_slot) == (input.tick, input.player_slot)
            });
            run = if same { run + 1 } else { 1 };
            if run > rules.max_per_tick || !Self::holds(input, before, record, &cx) {
                return Err(CarryFlaw::Pending(at));
            }
        }
        Ok(Self(carry.clone()))
    }

    fn check_player_slot(
        player_slot: PlayerSlot,
        carried: &CarriedPlayerSlot,
        record: &Checkpoint,
        cx: &CarryCx<'_>,
    ) -> Result<(), CarryFlaw> {
        let rules = cx.terms.inputs;
        let stamps = carried.stamps;
        let past = carried
            .spill
            .tick
            .since(record.tick)
            .is_some_and(|lead| lead > rules.max_lead);
        if carried.spill.count > rules.max_per_tick || (carried.spill.count != 0 && past) {
            return Err(CarryFlaw::Spill(player_slot));
        }
        match &carried.control {
            Control::Player { delegation, chain } => {
                delegation
                    .check(&cx.terms.server_key, cx.session_id)
                    .map_err(|_| CarryFlaw::Scope(player_slot))?;
                if chain.player_slot() != player_slot || chain.next_seq() != stamps.total {
                    return Err(CarryFlaw::Chain(player_slot));
                }
                let counted = match stamps.last {
                    Some(_) => (1..=rules.max_per_tick).contains(&stamps.at_last),
                    None => stamps.at_last == 0 && stamps.total == InputSeq::ZERO,
                };
                let total = stamps.total.get();
                let past = total > rules.most_inputs_by(record.tick);
                if !counted || u64::from(stamps.at_last) > total || past {
                    return Err(CarryFlaw::Stamps(player_slot));
                }
            }
            Control::Bot | Control::Open | Control::Reserved => {
                if stamps != StampCount::default() {
                    return Err(CarryFlaw::Stamps(player_slot));
                }
            }
        }
        Ok(())
    }

    /// Whether `input`, after `before`, is one a log holds still to apply at `record`'s boundary.
    fn holds(
        input: &CarriedInput,
        before: Option<&CarriedInput>,
        record: &Checkpoint,
        cx: &CarryCx<'_>,
    ) -> bool {
        let rules = cx.terms.inputs;
        let applies = record
            .carry
            .player_slots
            .get(input.player_slot.index())
            .is_some_and(|player_slot| {
                matches!(player_slot.control, Control::Player { .. } | Control::Bot)
            });
        let in_order = before.is_none_or(|before| {
            (before.tick, before.player_slot) <= (input.tick, input.player_slot)
        });
        let fits = u64::try_from(input.payload.len())
            .is_ok_and(|len| len <= u64::from(rules.max_payload_len));
        let within = input
            .tick
            .since(record.tick)
            .is_some_and(|lead| lead <= rules.max_lead);
        applies && within && in_order && fits
    }

    pub(super) fn into_inner(self) -> LogCarry {
        self.0
    }
}

/// The main key of the player who controls `player_slot`, if one does.
fn main_key(player_slot: &CarriedPlayerSlot) -> Option<&MainKey> {
    match &player_slot.control {
        Control::Player { delegation, .. } => Some(delegation.main_key()),
        Control::Bot | Control::Open | Control::Reserved => None,
    }
}

impl SessionLog {
    /// The log's own state at the boundary before the next tick, as a checkpoint there carries
    /// it.
    pub(super) fn carry(&self) -> LogCarry {
        let player_slots = (0..)
            .map(PlayerSlot::new)
            .zip(self.control.iter())
            .map(|(at, player_slot)| CarriedPlayerSlot {
                control: player_slot
                    .control
                    .map(|delegation| Box::new(self.entries.delegation(delegation).clone())),
                leaver: player_slot.leaver,
                stamps: player_slot.stamps,
                spill: self.schedule.spill(at),
            })
            .collect();
        let pending = self
            .schedule
            .pending()
            .into_iter()
            .map(|due| {
                let input = self.entries.input(due.index);
                CarriedInput {
                    tick: due.tick,
                    player_slot: due.player_slot,
                    stamp: input.stamp,
                    payload: input.payload.to_vec(),
                }
            })
            .collect();
        LogCarry {
            player_slots,
            pending,
        }
    }

    /// Starts the log, a new one that took nothing, at the checkpoint `record`, which the server
    /// key's `signature` signs, as a log file that starts there gives it: the segment it starts
    /// is the log's first, the log holds no entry before its boundary, and its own state there is
    /// the record's carry, which the server signed. An error for a record the server key did not
    /// sign, one of segment 0 or at tick 0, and a carry no log holds, as `CheckedCarry` checks it.
    pub(super) fn start_at_checkpoint(
        &mut self,
        record: Checkpoint,
        signature: &Signature,
    ) -> Result<(), CheckpointError> {
        debug_assert!(
            self.entries.len() == 0 && self.next_tick() == Tick::ZERO,
            "a log starts at a checkpoint before it takes anything"
        );
        let signed = InSession {
            session_id: self.session_id,
            record: &record,
        };
        let server_key = self.header.terms.server_key;
        if !self.checks.verifies(signature, &server_key, &signed) {
            return Err(CheckpointError::BadSignature);
        }
        if record.segment == 0 {
            return Err(CheckpointError::Segment);
        }
        if record.tick == Tick::ZERO {
            return Err(CheckpointError::Empty);
        }
        let carry = self
            .check_carry(&record)
            .map_err(CheckpointError::BadCarry)?;
        self.entries.start_at(record.tick);
        let entries = self.entries.at();
        self.take_carry(carry, iter::repeat(None));
        let logged = LoggedCheckpoint {
            record,
            signature: *signature,
        };
        self.record.clear();
        logged.write(&mut self.record);
        let segment = logged.record.segment;
        self.room.started_at(segment, len(self.record.len()));
        let boundary = Boundary {
            entries,
            head_signers: vec![None; self.control.len()],
            pending: self.schedule.pending().into_iter().copied().collect(),
            file_len: self.room.file_len(),
        };
        let start = SegmentStart {
            tick: logged.record.tick,
            checkpoint: Some(logged),
            boundary: Some(boundary),
        };
        self.segments = Segments::from_checkpoint(segment, start);
        self.base = Some(segment);
        Ok(())
    }

    /// The carry of `record`, once it holds a state this log holds at the record's boundary.
    pub(super) fn check_carry(&self, record: &Checkpoint) -> Result<CheckedCarry, CarryFlaw> {
        CheckedCarry::new(
            record,
            CarryCx {
                terms: &self.header.terms,
                session_id: &self.session_id,
                player_slots: self.control.len(),
            },
        )
    }

    /// Takes `carry`, the log's own state at a checkpoint's boundary, as who controls each
    /// player_slot and when each input still to apply applies, each player slot's chain head signed
    /// by the delegation `head_signers` gives: what a load goes back to, and what a log file that
    /// starts at the checkpoint starts from. The carried inputs are logged again, after the entries
    /// the log holds.
    pub(super) fn take_carry(
        &mut self,
        carry: CheckedCarry,
        head_signers: impl IntoIterator<Item = Option<u32>>,
    ) {
        let LogCarry {
            player_slots,
            pending,
        } = carry.into_inner();
        let mut control = Vec::with_capacity(player_slots.len());
        let mut spills = Vec::with_capacity(player_slots.len());
        for (carried, head_signer) in player_slots.into_iter().zip(head_signers) {
            let held = carried.control.map(|delegation| {
                self.entries
                    .delegation_index(&delegation)
                    .unwrap_or_else(|| self.entries.push_delegation(*delegation))
            });
            control.push(PlayerSlotState {
                control: held,
                leaver: carried.leaver,
                stamps: carried.stamps,
                head_signer,
            });
            spills.push(carried.spill);
        }
        let mut due = Vec::with_capacity(pending.len());
        for input in &pending {
            let index = self.entries.push_input(PlayerInput {
                player_slot: input.player_slot,
                stamp: input.stamp,
                payload: &input.payload,
            });
            due.push(InputOrder {
                tick: input.tick,
                player_slot: input.player_slot,
                index,
            });
        }
        self.control = control.into_iter().collect();
        self.schedule = InputSchedule::restored(self.header.terms.inputs, spills, due);
    }
}
