use bevy_ecs::entity::Entity;
use bevy_ecs::system::{Query, Res, SystemState};
use bevy_ecs::world::World;
use campfire_actions::{BarChange, MakingBar, PlayerBars};
use campfire_common::PlayerSlot;
use campfire_declarations::ById;
use campfire_names::Filter;
use campfire_players::{PlayerResources, PlayerRowsMut, PlayersWorld};
use campfire_script::{Effect, EffectKind, Frame};
use campfire_sim::{SimTick, SimWorld, StableId};
use campfire_units::{Owner, TagBook};
use campfire_values::ActionId;

use crate::build_book::BuildBook;
use crate::node::Node;
use crate::power_outage::PowerOutage;
use crate::queue_pace::QueuePaces;
use crate::queued_spec::QueuedSpec;
use crate::train_queue::{QueueIndex, TrainQueue};

/// A change of production a call queued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProductionEffect {
    /// The power of `player` is cut to `outage`'s end, or to the end of the one it holds when that
    /// is later (04-capabilities/production.md, An outage cuts a player's power).
    Outage {
        player: PlayerSlot,
        outage: PowerOutage,
    },
    /// What the node `unit` holds set to `amount`; nothing to a unit that is no node.
    NodeAmount { unit: StableId, amount: u32 },
    /// `player` barred from making a unit of a type `filter`, of tags alone, selects, or allowed
    /// it again, as `change` says (04-capabilities/actions.md, A player may be barred from making
    /// units).
    Making {
        player: PlayerSlot,
        filter: Filter,
        change: BarChange,
    },
    /// Each train the units of `player` queue of a type `filter`, of tags alone, selects
    /// cancelled, as its player's cancel of it (04-capabilities/production.md, A call cancels a
    /// player's trains).
    CancelTrains { player: PlayerSlot, filter: Filter },
}

impl Effect for ProductionEffect {
    const KIND: EffectKind = EffectKind::Change;

    fn apply(self, world: &mut World, _: &mut Frame) {
        match self {
            Self::Outage { player, outage } => {
                let Some(player) = world.player_entity(player) else {
                    return;
                };
                let held = world.get::<PowerOutage>(player).copied();
                let outage = held.map_or(outage, |held| held.joined(outage));
                world.entity_mut(player).insert(outage);
            }
            Self::NodeAmount { unit, amount } => {
                let node = world
                    .entity_of(unit)
                    .and_then(|unit| world.get_mut::<Node>(unit));
                if let Some(mut node) = node {
                    node.set_amount(amount);
                }
            }
            Self::Making {
                player,
                filter,
                change,
            } => {
                let bar = MakingBar::new(filter, Self::made_by(world, filter));
                PlayerBars::set_making(world, player, bar, change);
            }
            Self::CancelTrains { player, filter } => {
                let made = Self::made_by(world, filter);
                Self::cancel_trains(world, player, &made);
            }
        }
    }
}

impl ProductionEffect {
    /// The trains and builds of the match of a type whose own tags `filter` selects, in order.
    fn made_by(world: &World, filter: Filter) -> Vec<ActionId> {
        let tags = world.resource::<TagBook>();
        let queued = world.resource::<ById<ActionId, QueuedSpec>>();
        let trains = queued
            .into_iter()
            .filter_map(|(action, queued)| Some((action, queued.train()?.unit_type)));
        let builds = world.resource::<BuildBook>().made();
        let mut made: Vec<ActionId> = trains
            .chain(builds)
            .filter(|&(_, unit_type)| filter.selects_tags(tags.own(unit_type)))
            .map(|(action, _)| action)
            .collect();
        made.sort_unstable();
        made
    }

    /// Cancels each train of an action of `made` that the units of `player` queue, dead or not,
    /// by their stable ids, each queue from its end: its player gets back what it paid, and a
    /// head's leaving starts the next one's time at the tick's end. An entry whose refund would
    /// carry an amount past an `i64` stays, as a cancel of it does.
    fn cancel_trains(world: &mut World, player: PlayerSlot, made: &[ActionId]) {
        let mut state = SystemState::<(
            Query<'_, '_, (Entity, &StableId, &Owner, &mut TrainQueue)>,
            QueuePaces<'_, '_>,
            QueueIndex<'_>,
            PlayerRowsMut<'_, '_, PlayerResources>,
            Res<'_, SimTick>,
        )>::new(world);
        let (mut units, paces, mut queues, mut resources, tick) = state
            .get_mut(world)
            .expect("a match of production holds the books its queues pace by");
        let now = tick.end();
        let mut owned: Vec<(StableId, Entity)> = units
            .iter()
            .filter(|(_, _, owner, queue)| {
                owner.player_slot() == player
                    && queue
                        .entries()
                        .iter()
                        .any(|queued| made.binary_search(&queued.action).is_ok())
            })
            .map(|(entity, &id, ..)| (id, entity))
            .collect();
        owned.sort_unstable();
        let pace = paces.of(Some(player));
        for (id, entity) in owned {
            let (_, _, _, mut queue) = units.get_mut(entity).expect("a unit of the queues");
            for place in (0..queue.entries().len()).rev() {
                if made.binary_search(&queue.entries()[place].action).is_err() {
                    continue;
                }
                let paid = queue.paid(place).expect("an entry of the queue");
                let refunded = paid.is_empty()
                    || resources
                        .of_player_slot_mut(player)
                        .expect("a train that paid resources runs in a match with them")
                        .refund(paid);
                if refunded {
                    queue.remove(place, now, pace, &mut queues.of(id, entity));
                }
            }
        }
        state.apply(world);
    }
}
