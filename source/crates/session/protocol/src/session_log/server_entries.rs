//! The server's inputs a log takes.

use crate::control::Control;
use crate::delegation::Delegation;
use crate::input_chain::InputChain;
use crate::player_input::PlayerInput;
use crate::player_slot_change::{PlayerSlotChange, PlayerSlotChangeKind, Taken};
use crate::server_input::{EncodedPlace, PlacedInput, ServerInput};
use crate::session_log::error::ServerInputError;
use crate::session_log::journal::Journal;
use crate::session_log::log_entries::Served;
use crate::session_log::wire::{len, put};
use crate::session_log::{SessionLog, journal_kinds};
use crate::signature::Signature;
use crate::signer::Signer;

/// A server input the log checked and has yet to log, with what it does to its player slot's
/// controller, which a caller's rule may refuse first, as the session's `[players]` does.
#[derive(Debug)]
pub struct ServerServe<'l, 'i> {
    log: &'l mut SessionLog,
    input: ServerInput<'i>,
    change: Option<PlayerSlotChangeKind>,
}

impl ServerServe<'_, '_> {
    /// What the input does to its player slot's controller, if anything.
    pub const fn change(&self) -> Option<PlayerSlotChangeKind> {
        self.change
    }

    /// Logs the input, signed by `server`, of the terms' server key, when the file and `journal`
    /// have room for it. A signature the log made over the message it wrote needs no check, which
    /// is the most a server input costs.
    pub fn log(
        self,
        server: &Signer,
        journal: Option<&mut Journal>,
    ) -> Result<(), ServerInputError> {
        let Self { log, input, change } = self;
        log.debug_server(server);
        let placed = EncodedPlace {
            session_id: log.session_id,
            place: log.next_place(),
            input: &log.record[1..],
        };
        let signature = server.sign_with(&placed, &mut log.message);
        debug_assert!(
            {
                let whole = PlacedInput {
                    input: &input,
                    session_id: log.session_id,
                    place: log.next_place(),
                };
                let server_key = log.header.terms.server_key;
                log.checks.verifies(&signature, &server_key, &whole)
            },
            "a signature the log made over a server input's encoding is one over the input"
        );
        log.take_server(input, change, &signature, journal)
    }
}

impl SessionLog {
    /// What a server input would do to its player slot's controller, logged now, as its structure
    /// allows, before its signature is checked: a join from what the player slot is, a leave to
    /// what it becomes, or nothing; an error for an input the log refuses. A bot's commands need a
    /// player slot a bot plays, a payload within the max length and a place, as a player's inputs
    /// spill past a tick's max inputs, within the max input lead past the next tick; a join a
    /// player slot no player controls, and of a reserved one its leaver, by a main key that
    /// controls no other player slot; a renewal, a leave and a link's change a player slot a player
    /// controls, a renewal by the same main key; a delegation this session's.
    fn change_of(
        &self,
        input: &ServerInput<'_>,
    ) -> Result<Option<PlayerSlotChangeKind>, ServerInputError> {
        let terms = &self.header.terms;
        let state = self
            .control
            .get(input.player_slot())
            .ok_or(ServerInputError::UnknownPlayerSlot)?;
        let scope = |delegation: &Delegation| {
            delegation
                .check(&terms.server_key, &self.session_id)
                .map_err(ServerInputError::Scope)
        };
        let player_key = match state.control {
            Control::Player { delegation, .. } => {
                Some(*self.entries.delegation(delegation).main_key())
            }
            Control::Bot | Control::Open | Control::Reserved => None,
        };
        match input {
            ServerInput::Bot { payload, .. } => {
                if !matches!(state.control, Control::Bot) {
                    return Err(ServerInputError::NotBot);
                }
                if len(payload.len()) > u64::from(terms.inputs.max_payload_len) {
                    return Err(ServerInputError::PayloadTooLarge);
                }
                let next = self.next_tick();
                if !self.schedule.admits(input.player_slot(), [next], next) {
                    return Err(ServerInputError::AheadOfTime);
                }
                Ok(None)
            }
            ServerInput::Join { delegation, .. } => {
                scope(delegation)?;
                let own = state.leaver == Some(*delegation.main_key());
                let from = match state.control {
                    Control::Player { .. } => return Err(ServerInputError::Occupied),
                    _ if own => Taken::Own,
                    Control::Reserved => return Err(ServerInputError::Reserved),
                    Control::Open => Taken::Open,
                    Control::Bot => Taken::Bot,
                };
                if self.control.holds(delegation.main_key(), &self.entries) {
                    return Err(ServerInputError::MainKeyHeld);
                }
                Ok(Some(PlayerSlotChangeKind::Joined { from }))
            }
            ServerInput::Renew { delegation, .. } => {
                let main_key = player_key.ok_or(ServerInputError::NotPlayer)?;
                if main_key != *delegation.main_key() {
                    return Err(ServerInputError::OtherPlayer);
                }
                scope(delegation)?;
                Ok(None)
            }
            ServerInput::Leave { becomes, .. } => {
                player_key.ok_or(ServerInputError::NotPlayer)?;
                Ok(Some(PlayerSlotChangeKind::Left { becomes: *becomes }))
            }
            ServerInput::Connected { .. } | ServerInput::Disconnected { .. } => {
                player_key.ok_or(ServerInputError::NotPlayer)?;
                Ok(None)
            }
        }
    }

    /// Logs a server input before the next tick, with the server key's `signature` over it at its
    /// place, the next server input logged there: what `change_of` allows, and the log's file and
    /// journal have room for, a bot's commands applying in the next tick in player slot order,
    /// among the players' inputs, or, past the tick's max inputs, in the first later tick its
    /// player slot's inputs leave room in. A join or a leave of a player slot drops the inputs its
    /// player logged that were still to apply, and changes the controller from the next tick on. A
    /// refused input leaves the log unchanged.
    pub(crate) fn record_server(
        &mut self,
        input: ServerInput<'_>,
        signature: &Signature,
        journal: Option<&mut Journal>,
    ) -> Result<(), ServerInputError> {
        let change = self.server_change(&input)?;
        let placed = EncodedPlace {
            session_id: self.session_id,
            place: self.next_place(),
            input: &self.record[1..],
        };
        let server_key = self.header.terms.server_key;
        if !self.checks.verifies(signature, &server_key, &placed) {
            return Err(ServerInputError::BadSignature);
        }
        self.take_server(input, change, signature, journal)
    }

    /// Logs a server input as `record_server` does, signed here by `server`, of the terms'
    /// server key. A signature the log made over the message it wrote needs no check, which is
    /// the most a server input costs.
    pub fn serve(
        &mut self,
        input: ServerInput<'_>,
        server: &Signer,
        journal: Option<&mut Journal>,
    ) -> Result<(), ServerInputError> {
        self.serving(input)?.log(server, journal)
    }

    /// `input` checked as `change_of` checks it, its record written, to be logged by
    /// `ServerServe::log` once what it does to its player slot's controller passes a caller's rule.
    pub fn serving<'l, 'i>(
        &'l mut self,
        input: ServerInput<'i>,
    ) -> Result<ServerServe<'l, 'i>, ServerInputError> {
        let change = self.server_change(&input)?;
        Ok(ServerServe {
            log: self,
            input,
            change,
        })
    }

    /// What `input` does to its player slot's controller, when `change_of` allows it, its record,
    /// its kind's byte and its encoding, written into the log's record.
    fn server_change(
        &mut self,
        input: &ServerInput<'_>,
    ) -> Result<Option<PlayerSlotChangeKind>, ServerInputError> {
        let change = self.change_of(input)?;
        self.record.clear();
        self.record.push(journal_kinds::JOURNAL_SERVER);
        input.encode(&mut self.record);
        Ok(change)
    }

    /// Logs a server input whose record `server_change` wrote, with its `signature`, when the
    /// file and `journal` have room for it.
    fn take_server(
        &mut self,
        input: ServerInput<'_>,
        change: Option<PlayerSlotChangeKind>,
        signature: &Signature,
        journal: Option<&mut Journal>,
    ) -> Result<(), ServerInputError> {
        put(&mut self.record, signature);
        let growth = self.entry_growth();
        if !self.has_room(growth, journal.as_deref()) {
            return Err(ServerInputError::LogFull);
        }
        debug_assert!(self.result.is_none(), "a session that ended takes no input");
        let player_slot = input.player_slot();
        let next = self.next_tick();
        let served = match input {
            ServerInput::Bot { payload, .. } => {
                let index = self.entries.push_input(PlayerInput {
                    player_slot,
                    stamp: next,
                    payload,
                });
                let _ = self.schedule.schedule(&self.entries, index, next);
                Served::Bot { input: index }
            }
            ServerInput::Join { delegation, .. } => {
                let chain = InputChain::joined(player_slot, delegation.id(), self.next_place());
                let index = self.entries.push_delegation(delegation);
                self.control.join(player_slot, index, chain);
                self.schedule.forget(player_slot);
                Served::Join {
                    player_slot,
                    delegation: index,
                }
            }
            // The chain's head stays the old key's until the new key signs an input: a receipt
            // names the key that signed its head, which the player's client then no longer holds.
            ServerInput::Renew { delegation, .. } => {
                let index = self.entries.push_delegation(delegation);
                self.control.renew(player_slot, index);
                Served::Renew {
                    player_slot,
                    delegation: index,
                }
            }
            ServerInput::Leave {
                reason, becomes, ..
            } => {
                self.control.leave(player_slot, becomes, &self.entries);
                self.schedule.forget(player_slot);
                Served::Leave {
                    player_slot,
                    reason,
                    becomes,
                }
            }
            ServerInput::Connected { .. } => Served::Connected { player_slot },
            ServerInput::Disconnected { .. } => Served::Disconnected { player_slot },
        };
        if let Some(kind) = change {
            self.changes.push(PlayerSlotChange {
                tick: next,
                player_slot,
                kind,
            });
        }
        self.entries.push_server(served, *signature);
        self.server_since += 1;
        let mut journal = journal;
        self.took_entry(growth, journal.as_deref_mut());
        if let Some(journal) = journal {
            match served {
                Served::Join { .. } | Served::Renew { .. } | Served::Leave { .. } => {
                    journal.durable_mut().forget(player_slot);
                }
                Served::Bot { .. } | Served::Connected { .. } | Served::Disconnected { .. } => {}
            }
        }
        Ok(())
    }
}
