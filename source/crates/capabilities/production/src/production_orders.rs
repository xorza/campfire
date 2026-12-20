use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::observer::On;
use bevy_ecs::query::{Allow, Has, QueryData};
use bevy_ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy_ecs::world::World;
use campfire_actions::{BarredOrder, PlayerBars, UnitCommand};
use campfire_common::{PlayerSlot, Tick};
use campfire_declarations::ById;
use campfire_math::Rounding;
use campfire_players::{
    DroppedOrders, GainKind, OrderedUnits, PlayerResources, PlayerRows, PlayerRowsMut,
    ResourceAmount, TickCommands,
};
use campfire_sim::{DueIndex, SimTick, StableId, UnitDues, Unpredicted};
use campfire_units::{
    Dead, GroundPoint, MapBook, OrderKind, RidersCalledOut, StatusTags, UnitOrdered, UnitsWorld,
};
use campfire_values::{Team, UnitType};
use campfire_vision::SeenTargets;

use crate::Production;
use crate::build_book::BuildBook;
use crate::builder::{BuildOrder, Builder};
use crate::docker::{DockOrder, Docker};
use crate::gatherer::{GatherOrder, GatherStep, Gatherer, NodeAt};
use crate::orders_form::OrdersForm;
use crate::production_directive::ProductionDirective;
use crate::production_drop_cause::ProductionDropCause;
use crate::queue_pace::{QueuePace, QueuePaces};
use crate::rally::Rally;
use crate::rally_target::RallyTarget;
use crate::repairer::{RepairOrder, Repairer};
use crate::sell_data::SellSpec;
use crate::site::Site;
use crate::sold::Sold;
use crate::train_queue::{QueueIndex, TrainQueue};

/// The tick's orders of production: those that cancel a train or a build, set a rally or sell a
/// building.
#[derive(Debug)]
pub struct ProductionOrders;

impl ProductionOrders {
    /// The observer that sets a unit's build order, gather loop, repair and dock order as an
    /// order is given: a build's, a gather's, a repair's or a dock's sets its own and ends the
    /// others, and any other order ends them all. A unit with none keeps its parts untouched.
    pub(super) fn ordered(
        ordered: On<'_, '_, UnitOrdered>,
        mut units: Query<
            '_,
            '_,
            (
                &StableId,
                Option<&mut Builder>,
                Option<&mut Gatherer>,
                Option<&mut Repairer>,
                Option<&mut Docker>,
            ),
            Allow<Unpredicted>,
        >,
        (mut builders, mut gatherers, mut repairers, mut dockers): (
            ResMut<'_, DueIndex<Builder>>,
            ResMut<'_, DueIndex<Gatherer>>,
            ResMut<'_, DueIndex<Repairer>>,
            ResMut<'_, DueIndex<Docker>>,
        ),
    ) {
        let entity = ordered.entity;
        let Ok((&id, builder, gatherer, repairer, docker)) = units.get_mut(entity) else {
            return;
        };
        let (mut build, mut gather, mut repair, mut dock) = (None, None, None, None);
        match ordered.order {
            OrderKind::Build { slot, target } => build = Some(BuildOrder { slot, target }),
            OrderKind::Gather { slot, node, from } => {
                gather = Some(GatherOrder {
                    slot,
                    node: NodeAt {
                        node,
                        position: from,
                    },
                    step: GatherStep::Ordered,
                });
            }
            OrderKind::Repair { target } => {
                repair = Some(RepairOrder {
                    target,
                    holds: false,
                });
            }
            OrderKind::Dock { target } => {
                dock = Some(DockOrder {
                    dock: target,
                    docked: None,
                });
            }
            OrderKind::Use { .. }
            | OrderKind::Enter { .. }
            | OrderKind::Attack
            | OrderKind::Move { .. }
            | OrderKind::Aim { .. }
            | OrderKind::Other => {}
            OrderKind::Exit { .. } | OrderKind::Evacuate => return,
        }
        if let Some(mut builder) = builder
            && (build.is_some() || builder.order().is_some())
        {
            builder.set(build, &mut UnitDues::new(&mut builders, id, entity));
        }
        if let Some(mut gatherer) = gatherer
            && (gather.is_some() || gatherer.order().is_some())
        {
            gatherer.set(gather, &mut UnitDues::new(&mut gatherers, id, entity));
        }
        if let Some(mut repairer) = repairer
            && (repair.is_some() || repairer.order().is_some())
        {
            repairer.set(repair, &mut UnitDues::new(&mut repairers, id, entity));
        }
        if let Some(mut docker) = docker
            && (dock.is_some() || docker.order().is_some())
        {
            docker.set(dock, &mut UnitDues::new(&mut dockers, id, entity));
        }
    }

    /// Applies each order of the tick, in input order, to each of its units by stable id that its
    /// player controls, so two orders of a tick apply as they were sent
    /// (04-capabilities/control.md, One system applies a capability's orders), and writes each
    /// drop, with its cause, in `dropped`. A predicting client's form `S` skips the orders that
    /// are the server's, refunds nothing and removes no site: the server's word comes back.
    pub(super) fn apply<S: OrdersForm>(
        (tick, map): (Res<'_, SimTick>, Res<'_, MapBook>),
        (mut orders, mut dropped): (
            TickCommands<'_, '_, ProductionDirective>,
            ResMut<'_, DroppedOrders<ProductionDropCause>>,
        ),
        (builds, sales): (Res<'_, BuildBook>, Res<'_, ById<UnitType, SellSpec>>),
        (mut resources, bars, visible): (
            PlayerRowsMut<'_, '_, PlayerResources>,
            PlayerRows<'_, '_, PlayerBars>,
            SeenTargets<'_, '_, S>,
        ),
        mut units: OrderedUnits<'_, '_, Ordered<S>>,
        (mut commands, mut refund, mut cancelled, mut sold): (
            Commands<'_, '_>,
            Local<'_, Vec<ResourceAmount>>,
            Local<'_, Vec<Entity>>,
            Local<'_, Vec<Entity>>,
        ),
        (mut queues, paces): (QueueIndex<'_>, QueuePaces<'_, '_>),
    ) {
        let now = tick.start();
        dropped.start(now);
        cancelled.clear();
        sold.clear();
        orders.for_each(|order| {
            if S::PREDICTS && order.directive.is_servers() {
                return;
            }
            dropped.open(order.player_slot, order.number);
            let mut controlled = false;
            units.for_each_mut(&order, |id, entity, parts| {
                controlled = true;
                let mut applying = Applying {
                    now,
                    player_slot: order.player_slot,
                    entity,
                    resources: &mut resources,
                };
                let applied = match order.directive {
                    ProductionDirective::CancelTrain { place } => {
                        let pace = paces.of(Some(order.player_slot));
                        let queue = &mut queues.of(id, entity);
                        applying.cancel_train::<S>(parts, usize::from(place), pace, queue)
                    }
                    ProductionDirective::CancelBuild => {
                        let scratch = (&mut *refund, &mut *cancelled);
                        applying.cancel_build::<S>(parts, &builds, &mut commands, scratch)
                    }
                    ProductionDirective::Rally { target } => {
                        let target = target.map(|target| match target {
                            RallyTarget::Point(GroundPoint { x, z }) => {
                                let [x, z] = map.bounds.clamp_ground([x, z]);
                                RallyTarget::Point(GroundPoint { x, z })
                            }
                            unit @ RallyTarget::Unit(_) => unit,
                        });
                        Self::rally::<S>(parts, target, &visible)
                    }
                    ProductionDirective::Sell
                        if PlayerBars::refuse(
                            bars.of_player_slot(order.player_slot),
                            order.source,
                            *parts.0.0,
                            BarredOrder::Command(UnitCommand::Sell),
                        ) =>
                    {
                        Err(ProductionDropCause::Barred)
                    }
                    ProductionDirective::Sell => {
                        applying.sell::<S>(parts, &sales, &mut commands, &mut sold)
                    }
                };
                match applied {
                    Ok(()) => dropped.take(),
                    Err(cause) => dropped.refuse(Some(id), cause),
                }
            });
            if !controlled {
                dropped.refuse(None, ProductionDropCause::NoUnit);
            }
        });
        dropped.close();
    }

    /// Sets a producer's rally point, dead or not: a point, a unit its player's vision group
    /// sees, or none. A rally is the server's, which no client holds.
    fn rally<S: OrdersForm>(
        ((_, team), (_, _, rally), ..): OrderedItem<'_, '_, S>,
        target: Option<RallyTarget>,
        visible: &SeenTargets<'_, '_, S>,
    ) -> Result<(), ProductionDropCause> {
        let mut rally = S::rally(rally).ok_or(ProductionDropCause::NoRally)?;
        if let Some(RallyTarget::Unit(unit)) = target
            && !team.is_some_and(|&team| visible.sees(team, unit))
        {
            return Err(ProductionDropCause::Hidden);
        }
        rally.set_if_neq(Rally::new(target));
        Ok(())
    }
}

/// What an order of production reads and changes of each of its units, in the form `S`: its type
/// and team, its train queue, its site and, in the server's form, its rally, whether it is dead
/// or sold, and its status tags.
type Ordered<S> = (
    (&'static UnitType, Option<&'static Team>),
    (
        Option<&'static mut TrainQueue>,
        Option<&'static Site>,
        <S as OrdersForm>::Rally,
    ),
    (Has<Dead>, Has<Sold>),
    Option<&'static mut StatusTags>,
);

type OrderedItem<'w, 's, S> = <Ordered<S> as QueryData>::Item<'w, 's>;

/// An order of production as it applies to one of its units: the tick, the order's player and
/// its resources, and the unit.
#[derive(Debug)]
struct Applying<'a, 'w, 's> {
    now: Tick,
    player_slot: PlayerSlot,
    entity: Entity,
    resources: &'a mut PlayerRowsMut<'w, 's, PlayerResources>,
}

impl Applying<'_, '_, '_> {
    /// Gives the order's player `amounts` back; whether its amounts take them. A predicting
    /// client's form `S` refunds nothing, as a player's resources are the server's
    /// (10-replication-audiences.md, Prediction reads only what its client holds): its cancel
    /// stands as the server's refund will.
    fn refunds<S: OrdersForm>(&mut self, amounts: &[ResourceAmount]) -> bool {
        S::PREDICTS
            || amounts.is_empty()
            || self
                .resources
                .of_player_slot_mut(self.player_slot)
                .expect("an order that paid resources runs in a match with them")
                .refund(amounts)
    }

    /// Cancels the entry at `place` of the unit's train queue as it stands, dead or not: the
    /// entry leaves, its player gets back the player resources it paid, and a head's leaving
    /// starts the next one's time in this tick, at `pace`.
    fn cancel_train<S: OrdersForm>(
        &mut self,
        (_, (queue, ..), ..): OrderedItem<'_, '_, S>,
        place: usize,
        pace: QueuePace<'_>,
        queues: &mut UnitDues<'_, TrainQueue>,
    ) -> Result<(), ProductionDropCause> {
        let mut queue = queue.ok_or(ProductionDropCause::NoEntry)?;
        let paid = queue.paid(place).ok_or(ProductionDropCause::NoEntry)?;
        if !self.refunds::<S>(paid) {
            return Err(ProductionDropCause::NoRoom);
        }
        queue.remove(place, self.now, pace, queues);
        Ok(())
    }

    /// Cancels a living site: its player gets back the build's `cancel_refund` of each player
    /// resource the build paid, each rounded down, and the site goes with no death, as a dead
    /// one refunds nothing. `cancelled` holds the sites this tick's orders cancelled, which are
    /// gone to the next. A site's removal is the server's, as a client removes no unit.
    fn cancel_build<S: OrdersForm>(
        &mut self,
        (_, (_, site, _), (dead, _), _): OrderedItem<'_, '_, S>,
        builds: &BuildBook,
        commands: &mut Commands<'_, '_>,
        (refund, cancelled): (&mut Vec<ResourceAmount>, &mut Vec<Entity>),
    ) -> Result<(), ProductionDropCause> {
        let entity = self.entity;
        let site = site
            .filter(|_| !dead && !cancelled.contains(&entity))
            .ok_or(ProductionDropCause::NoSite)?;
        let spec = builds
            .of(site.action())
            .expect("a site's build is in the book");
        refund.clear();
        refund.extend(site.paid().iter().map(|paid| ResourceAmount {
            resource: paid.resource,
            amount: spec.refund.of(paid.amount, Rounding::Floor),
        }));
        if !self.refunds::<S>(refund) {
            return Err(ProductionDropCause::NoRoom);
        }
        if !S::PREDICTS {
            commands.queue(move |world: &mut World| world.remove_units(&[entity]));
            cancelled.push(entity);
        }
        Ok(())
    }

    /// Starts the sale of a unit of a type of a sale, living, no site and not sold: its train
    /// queue empties at once and its player gains what each entry paid, as
    /// `BuildAssistant::sellObject` refunds its production (04-capabilities/production.md, A
    /// queue's money follows its producer out); its riders are called out; it is marked sold
    /// until its sale's time passes, and its engine tag `constructing` blocks its attacks,
    /// casts, uses and trains (04-capabilities/production.md, A building may be sold). `sold`
    /// holds the units this tick's orders sold. A sale is the server's.
    fn sell<S: OrdersForm>(
        &mut self,
        ((&unit_type, _), (queue, site, _), (dead, was_sold), status): OrderedItem<'_, '_, S>,
        sales: &ById<UnitType, SellSpec>,
        commands: &mut Commands<'_, '_>,
        sold: &mut Vec<Entity>,
    ) -> Result<(), ProductionDropCause> {
        let entity = self.entity;
        let spec = sales
            .get(unit_type)
            .filter(|_| !(site.is_some() || was_sold || dead || sold.contains(&entity)))
            .ok_or(ProductionDropCause::NoSale)?;
        if let Some(mut queue) = queue.filter(|queue| !queue.entries().is_empty()) {
            let paid = queue.take_paid();
            if !paid.is_empty() {
                let player = self.resources.of_player_slot_mut(self.player_slot);
                let mut player =
                    player.expect("an entry that paid resources runs in a match with them");
                for paid in &paid {
                    player.gain(paid.resource, paid.amount, GainKind::Refund);
                }
            }
        }
        // A sold container's riders leave (04-capabilities/interaction.md, A sold container
        // lets its riders out).
        commands.trigger(RidersCalledOut { entity });
        let mark = Sold::new(self.now, spec.time);
        if let Some(mut status) = status {
            let turned = status.turned(Production::CONSTRUCTING, true);
            status.set_if_neq(turned);
            commands.entity(entity).insert(mark);
        } else {
            let status = StatusTags::from([Production::CONSTRUCTING]);
            commands.entity(entity).insert((mark, status));
        }
        sold.push(entity);
        Ok(())
    }
}
