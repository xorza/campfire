//! The players' packets a log takes.

use campfire_common::Tick;

use crate::control::Control;
use crate::player_input::PlayerInput;
use crate::session_log::applied::Applied;
use crate::session_log::durable_head::DurableHead;
use crate::session_log::error::InputError;
use crate::session_log::file;
use crate::session_log::journal::Journal;
use crate::session_log::player_packet::PlayerPacket;
use crate::session_log::player_slot_control::TakenPacket;
use crate::session_log::wire::{at, len};
use crate::session_log::{SessionLog, journal_kinds};

impl SessionLog {
    /// Logs a player's packet before the next tick. Writes when each input applies into
    /// `applied`, which is cleared first: early when its stamp is more than the max input lead
    /// ahead; else at `max(stamp, next tick)`, or later,
    /// when the player's inputs before it fill that tick: a player's inputs fill each tick up to
    /// the max inputs per tick, in chain order, and the rest spill to the next. A packet is
    /// refused for what its client controls alone, so one that follows the rules is never
    /// refused, however the network groups its packets: more inputs than the max inputs per
    /// tick, in the packet or of one stamp; a stamp before the one before it; more inputs in all
    /// than the ticks up to the max input lead hold; a payload past the max length; or a bad
    /// signature; and for a player slot its player does not control now, or when the log's file or
    /// journal has no room for it and the session's end. Each count and length is checked before
    /// any input is hashed. A refused packet leaves the log unchanged.
    pub fn record<'a, I>(
        &mut self,
        packet: PlayerPacket<'_, I>,
        applied: &mut Vec<Applied>,
        journal: Option<&mut Journal>,
    ) -> Result<(), InputError>
    where
        I: IntoIterator<Item = (Tick, &'a [u8])>,
        I::IntoIter: Clone,
    {
        let PlayerPacket {
            player_slot,
            inputs,
            signature,
        } = packet;
        let inputs = inputs.into_iter();
        if inputs.clone().next().is_none() {
            return Err(InputError::EmptyPacket);
        }
        debug_assert!(self.result.is_none(), "a session that ended takes no input");
        let terms = &self.header.terms;
        let state = *self
            .control
            .get(player_slot)
            .ok_or(InputError::UnknownPlayer)?;
        let Control::Player {
            delegation,
            mut chain,
        } = state.control
        else {
            return Err(InputError::NotPlayer);
        };
        let session_key = self.entries.delegation(delegation).terms().session_key;
        let mut stamps = state.stamps;
        let mut count = 0;
        for (stamp, payload) in inputs.clone() {
            if len(payload.len()) > u64::from(terms.inputs.max_payload_len) {
                return Err(InputError::PayloadTooLarge);
            }
            count += 1;
            if count > terms.inputs.max_per_tick {
                return Err(InputError::TooManyInputs);
            }
            stamps.add(stamp, terms.inputs.max_per_tick)?;
        }
        if stamps.total.get() > terms.inputs.most_inputs_by(self.next_tick())
            || !self.schedule.admits(
                player_slot,
                inputs.clone().map(|(stamp, _)| stamp),
                self.next_tick(),
            )
        {
            return Err(InputError::AheadOfTime);
        }
        self.record.clear();
        self.record.push(journal_kinds::JOURNAL_PACKET);
        let written = PlayerPacket {
            player_slot,
            inputs: inputs.clone(),
            signature,
        };
        file::write_packet(&mut self.record, written);
        let growth = self.entry_growth();
        if !self.has_room(growth, journal.as_deref()) {
            return Err(InputError::LogFull);
        }
        for (stamp, payload) in inputs.clone() {
            chain.extend(stamp, payload);
        }
        let head = chain.signed_head(self.session_id);
        if !self.checks.verifies(signature, &session_key, &head) {
            return Err(InputError::BadSignature);
        }

        let taken = TakenPacket {
            delegation,
            chain,
            stamps,
        };
        self.control.took_packet(player_slot, taken);
        applied.clear();
        applied.reserve_exact(at(count));
        let next = self.next_tick();
        let start = self.entries.inputs_len();
        for (stamp, payload) in inputs {
            let index = self.entries.push_input(PlayerInput {
                player_slot,
                stamp,
                payload,
            });
            applied.push(self.schedule.schedule(&self.entries, index, next));
        }
        let end = self.entries.inputs_len();
        self.entries.push_packet(start..end, *signature);
        let mut journal = journal;
        self.took_entry(growth, journal.as_deref_mut());
        if let Some(journal) = journal {
            let head = DurableHead {
                delegation: *self.entries.delegation(delegation).id(),
                seq: chain.next_seq().back(1).expect("a packet holds an input"),
                head: chain.head(),
            };
            let record = journal.written() - 1;
            journal.durable_mut().journaled(record, player_slot, head);
        }
        Ok(())
    }
}
