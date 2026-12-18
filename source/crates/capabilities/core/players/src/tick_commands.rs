use std::marker::PhantomData;

use bevy_ecs::system::{Local, Res, SystemParam};
use campfire_common::PlayerSlot;
use campfire_declarations::MatchFacts;
use campfire_sim::{Addressee, StableId, TickInputs};
use campfire_units::Owner;
use campfire_visibility::OutView;

use crate::capability_directive::CapabilityDirective;
use crate::command_source::CommandSource;
use crate::commanded_units::CommandedUnits;
use crate::out_of_play::OutOfPlay;
use crate::player_rows::PlayerRows;
use crate::scripted_commands::{ScriptedCommand, ScriptedCommands};
use crate::tick_selects::TickSelects;

/// The orders of one capability among the tick's inputs, of directive `A`, each decoded as it is
/// read, in input order, each to the units its player commands at its place
/// (04-capabilities/control.md, An order goes to the units commanded at its place), which may be
/// none. A body that is no such order is left out, and so is each order of a player out of play in
/// a session whose players out of play see what a spectator sees: it would act on what its team
/// does not see (10-replication-audiences.md, A player out of play sees what its team sees, or what
/// a spectator sees). Then, on a match that computes the state, the orders the mode's scripts gave,
/// each to its own units, whatever sees them (04-capabilities/control.md, A mode orders units as
/// their owner does); a client holds none, and takes what they did from its server.
#[derive(SystemParam, Debug)]
pub struct TickCommands<'w, 's, A: CapabilityDirective> {
    inputs: Res<'w, TickInputs>,
    facts: Res<'w, MatchFacts>,
    out: PlayerRows<'w, 's, OutOfPlay>,
    selects: Res<'w, TickSelects>,
    scripted: Option<Res<'w, ScriptedCommands>>,
    commanded: PlayerRows<'w, 's, CommandedUnits>,
    /// The orders each player sent this tick so far, for the next one's number.
    sent: Local<'s, Vec<Sent>>,
    directive: PhantomData<A>,
}

/// An order of the tick: the player that sent it, its place among that player's orders of its
/// capability in the tick, which a client that predicts its own orders numbers alike, its directive,
/// who gave it, and the units its player commands at it, rising, which a system reaches through
/// `OrderedUnits` alone, so none forgets whose they are.
#[derive(Debug, Clone, Copy)]
pub struct TickCommand<'a, A> {
    pub player_slot: PlayerSlot,
    pub number: u32,
    pub directive: A,
    pub source: CommandSource,
    pub(crate) units: &'a [StableId],
}

#[derive(Debug, Clone, Copy)]
struct Sent {
    player_slot: PlayerSlot,
    orders: u32,
}

impl<A: CapabilityDirective> TickCommands<'_, '_, A> {
    /// Gives `apply` each order of the tick, in input order, then each the mode's scripts gave,
    /// in the order given, each numbered after its player's own.
    pub fn for_each(&mut self, mut apply: impl FnMut(TickCommand<'_, A>)) {
        let spectating = self.facts.visibility.out() == OutView::Spectators;
        self.sent.clear();
        for command in self.inputs.commands(Addressee::Capability(A::CAPABILITY)) {
            let player_slot = command.player_slot;
            if spectating && self.out.of_player_slot(player_slot).is_some() {
                continue;
            }
            let Some(directive) = A::decode(command.body) else {
                continue;
            };
            let units = self.selects.at(player_slot, command.place).or_else(|| {
                let held = self.commanded.of_player_slot(player_slot)?;
                Some(held.get())
            });
            let units = units.unwrap_or_default();
            apply(TickCommand {
                player_slot,
                number: number(&mut self.sent, player_slot),
                directive,
                source: CommandSource::Player,
                units,
            });
        }
        for ScriptedCommand {
            player_slot,
            units,
            body,
        } in (self.scripted.iter()).flat_map(|scripted| scripted.of(A::CAPABILITY))
        {
            let Some(directive) = A::decode(body) else {
                continue;
            };
            apply(TickCommand {
                player_slot,
                number: number(&mut self.sent, player_slot),
                directive,
                source: CommandSource::Mode,
                units,
            });
        }
    }
}

impl<A> TickCommand<'_, A> {
    /// Whether its player controls a unit of `owner`, which alone carries it out.
    pub fn controls(&self, owner: Owner) -> bool {
        owner.player_slot() == self.player_slot
    }
}

/// The number of `player_slot`'s next order, counted in `sent`.
fn number(sent: &mut Vec<Sent>, player_slot: PlayerSlot) -> u32 {
    let at = sent.iter().position(|sent| sent.player_slot == player_slot);
    let at = at.unwrap_or_else(|| {
        sent.push(Sent {
            player_slot,
            orders: 0,
        });
        sent.len() - 1
    });
    let number = sent[at].orders;
    sent[at].orders += 1;
    number
}
