use bevy_ecs::query::QueryItem;
use bevy_ecs::system::{Query, Res, ResMut};
use campfire_actions::ActionSlots;
use campfire_declarations::RoleForm;
use campfire_players::{DroppedOrders, OrderedUnits, TickCommands};
use campfire_sim::{EntityIndex, SimTick, StableId};
use campfire_stats::{Level, PlayerModifiers};
use campfire_values::PerkId;

use crate::learning::Learning;
use crate::perk_book::{Learner, PerkBook};
use crate::player_experience::PlayerExperience;
use crate::player_perks::PlayerPerks;
use crate::player_points::PlayerPoints;
use crate::points::Points;
use crate::progression_directive::ProgressionDirective;
use crate::progression_drop_cause::ProgressionDropCause;

/// The tick's orders that learn the next rank of a slot's action, or a perk.
#[derive(Debug)]
pub struct LearnOrders;

/// The parts of a player a learn of a perk reads and changes.
pub(crate) type PlayerLearns = (
    &'static mut PlayerPerks,
    Option<&'static mut PlayerPoints>,
    Option<&'static PlayerExperience>,
    &'static mut PlayerModifiers,
);

impl LearnOrders {
    /// Applies each learn order of the tick, in input order, so a second learn in a tick sees the
    /// point the first spent, and writes each drop, with its cause, in `dropped`: a client can
    /// send anything (04-capabilities/control.md, One system applies a capability's orders). A
    /// learn of a slot goes to each of its units by stable id that its player controls, dead or
    /// not: the next rank of the action in the slot, for a point, when the unit's level reaches
    /// the one the slot's kind gives that rank; it changes nothing under way. A learn of a perk
    /// goes to the order's player, which then holds the perk and its modifier, for its cost, when
    /// the player has its points, its level and the perks it requires, and lacks it
    /// (04-capabilities/progression.md, A science is a perk of a player); it is the server's,
    /// as no client predicts its player's state, so a predicting form `F` skips it.
    pub(super) fn learn<F: RoleForm>(
        tick: Res<'_, SimTick>,
        (mut orders, mut dropped): (
            TickCommands<'_, '_, ProgressionDirective>,
            ResMut<'_, DroppedOrders<ProgressionDropCause>>,
        ),
        learning: Learning<'_>,
        mut units: OrderedUnits<'_, '_, (&mut ActionSlots, &mut Points, &Level)>,
        (book, index): (Res<'_, PerkBook>, Res<'_, EntityIndex>),
        mut players: Query<'_, '_, PlayerLearns>,
    ) {
        dropped.start(tick.start());
        orders.for_each(|order| match order.directive {
            ProgressionDirective::Learn { slot } => {
                dropped.open(order.player_slot, order.number);
                let mut controlled = false;
                units.for_each_mut(&order, |id, _, (mut slots, mut points, &level)| {
                    controlled = true;
                    let learnable = slots
                        .slot(slot)
                        .is_some_and(|held| learning.learnable(held, *points, level));
                    if learnable {
                        points.spend();
                        slots.learn(slot);
                        dropped.take();
                    } else {
                        dropped.refuse(Some(id), ProgressionDropCause::NotLearnable);
                    }
                });
                if !controlled {
                    dropped.refuse(None, ProgressionDropCause::NoUnit);
                }
            }
            ProgressionDirective::LearnPerk { .. } if F::PREDICTS => {}
            ProgressionDirective::LearnPerk { perk } => {
                dropped.open(order.player_slot, order.number);
                let player = StableId::of_player(order.player_slot);
                let player = index.get(player).ok_or(ProgressionDropCause::NoUnit);
                let learned = player.and_then(|player| {
                    let held = players
                        .get_mut(player)
                        .expect("a player of a mode of perks holds its perks and modifiers");
                    Self::learn_perk(&book, perk, held)
                });
                match learned {
                    Ok(()) => dropped.take(),
                    Err(cause) => dropped.refuse(None, cause),
                }
            }
        });
        dropped.close();
    }

    /// Gives the player of `held` the perk `perk` of `book`, for its cost: the one way a perk is
    /// learned, by an order or by the mode's `learn_perk`.
    pub(crate) fn learn_perk(
        book: &PerkBook,
        perk: PerkId,
        (mut perks, mut points, experience, mut modifiers): QueryItem<'_, '_, PlayerLearns>,
    ) -> Result<(), ProgressionDropCause> {
        if !book.names().has(perk) {
            return Err(ProgressionDropCause::NoPerk);
        }
        let held = Learner {
            perks: perks.get(),
            barred: perks.barred(),
            points: points.as_deref().map(|points| points.get()),
            experience: experience.map(PlayerExperience::get),
        };
        let cost = book
            .learn_cost(perk, held)
            .ok_or(ProgressionDropCause::PerkRefused)?;
        points
            .as_mut()
            .expect("a perk of a cost is learned for points")
            .spend(cost);
        perks.add(perk);
        modifiers.add(book.modifier(perk));
        Ok(())
    }
}
