use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Has, Without};
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy_ecs::world::World;
use campfire_actions::{
    ActionBook, ActionKind, ActionProgress, ActionSlots, ActionTarget, AttackAim, ProgressIndexes,
    TargetTest, Targets,
};
use campfire_common::Ticks;
use campfire_declarations::{Role, Scratch};
use campfire_math::{Num, Vec3};
use campfire_navigation::{GroupBox, Party, PartyKey, Route};
use campfire_players::{DroppedOrders, OrderedUnits, TickCommands};
use campfire_sim::{DueIndex, DueUnit, Position, SimTick, UnitDues};
use campfire_units::{BuildTarget, Dead, Destination, GroundPoint, MapBook};
use campfire_values::{TagSet, Team, UnitTags};
use campfire_vision::{SeenTargets, TeamSight};

use crate::attack_move::AttackMove;
use crate::order_drop_cause::OrderDropCause;
use crate::orders_directive::OrdersDirective;
use crate::resetting::Resetting;
use crate::unit_order::{HeldOrder, OrderDues, OrderedUnit, UnitOrder};

/// The orders the tick's inputs give, in input order, each checked as a player's order needs, for
/// `apply_player_orders` to apply. Not state: it empties within the tick.
#[derive(Resource, Debug, Default)]
pub struct OrderQueue(Vec<(Entity, UnitOrder)>);

/// The parts of a unit a player's order checks.
type Commanded = (
    Option<&'static Team>,
    &'static Position,
    Has<Destination>,
    Option<&'static ActionSlots>,
    Option<&'static UnitTags>,
);

/// A unit of a group's move: its entity and where it stands.
#[derive(Debug, Clone, Copy)]
pub(super) struct Mover {
    entity: Entity,
    position: Vec3,
}

/// How a walk of a group's order walks: as a move, or as an attack-move, whose units' scans look
/// on the way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Walk {
    Move,
    AttackMove,
}

impl Walk {
    /// The order of one unit to walk to `x`, `z` so, as one of `party` when a group walks.
    const fn order(self, x: Num, z: Num, party: Option<Party>) -> UnitOrder {
        match self {
            Self::Move => UnitOrder::Move { x, z, party },
            Self::AttackMove => UnitOrder::AttackMove { x, z, party },
        }
    }
}

/// The orders of `orders` among the tick's inputs: each unit's checked, then applied.
#[derive(Debug)]
pub struct UnitOrders;

impl UnitOrders {
    /// Checks each order of the tick, in input order, so a later order in the tick wins, for each
    /// of its units, by stable id. An order to a unit its player does not control, that is dead or
    /// resets, is dropped, and so are a move of a unit that does not walk, an attack on a unit
    /// that is not a living enemy or that none of its weapons selects, a forced attack on any
    /// unit but a living one other than itself, or at a point, that none of its weapons selects
    /// (orders.md, A forced attack regards its target as an enemy), a slot's action of a kind
    /// other than a cast, a train or a gather, a gather at no unit, a build of a slot that holds
    /// none, and an order whose unit target its player's vision group does not see: a client can
    /// send anything. A use goes on to `interaction`, which drops one by a unit with no use slot or
    /// that the object's users do not select. A move or an attack-move to two units or more that
    /// walk moves them as a group: each walks to its own goal by the group's box, as one party,
    /// the order's. Each drop goes in `dropped`, with its cause.
    pub(super) fn check_player_orders<S: TeamSight>(
        (tick, map): (Res<'_, SimTick>, Res<'_, MapBook>),
        mut orders: TickCommands<'_, '_, OrdersDirective>,
        book: Res<'_, ActionBook>,
        (targets, visible): (Targets<'_, '_>, SeenTargets<'_, '_, S>),
        units: OrderedUnits<'_, '_, Commanded, (Without<Dead>, Without<Resetting>)>,
        (mut checked, mut dropped): (
            ResMut<'_, OrderQueue>,
            ResMut<'_, DroppedOrders<OrderDropCause>>,
        ),
        mut movers: Local<'_, Vec<Mover>>,
    ) {
        debug_assert!(checked.is_clear(), "the last tick applied its orders");
        let now = tick.start();
        dropped.start(now);
        orders.for_each(|order| {
            dropped.open(order.player_slot, order.number);
            let mut controlled = units.controlled(&order).peekable();
            if controlled.peek().is_none() {
                dropped.refuse(None, OrderDropCause::NoUnit);
                return;
            }
            let walk = match order.directive {
                OrdersDirective::Move { to } => Some((to, Walk::Move)),
                OrdersDirective::AttackMove { to } => Some((to, Walk::AttackMove)),
                _ => None,
            };
            if let Some((GroundPoint { x, z }, walk)) = walk {
                movers.clear();
                for (id, entity, (_, &at, walks, ..)) in controlled {
                    if walks {
                        movers.push(Mover {
                            entity,
                            position: at.get(),
                        });
                    } else {
                        dropped.refuse(Some(id), OrderDropCause::NoWalker);
                    }
                }
                let Some(group) = GroupBox::of(movers.iter().map(|mover| mover.position)) else {
                    return;
                };
                dropped.take();
                if let &[Mover { entity, .. }] = movers.as_slice() {
                    checked.0.push((entity, walk.order(x, z, None)));
                    return;
                }
                let goal = map.bounds.clamp_ground([x, z]);
                let key = PartyKey::Order {
                    tick: now,
                    player_slot: order.player_slot,
                    number: order.number,
                };
                for &Mover {
                    entity,
                    position: at,
                } in &*movers
                {
                    let [x, z] = group.goal_of(at, goal, map.bounds);
                    let party = Party {
                        key,
                        goal: map.bounds.ground_point(goal, at),
                    };
                    checked.0.push((entity, walk.order(x, z, Some(party))));
                }
                return;
            }
            for (id, entity, (team, _, _, slots, tags)) in controlled {
                let sees = |target| team.is_some_and(|&team| visible.sees(team, target));
                let holder = tags.map_or(TagSet::NONE, |tags| tags.tags);
                let usable = |slot| slots.is_some_and(|slots| slots.usable(&book, slot, holder));
                let armed = |aim| {
                    team.zip(slots).is_some_and(|(&team, slots)| {
                        let test = TargetTest {
                            book: &book,
                            targets: &targets,
                            team,
                            tags: holder,
                        };
                        slots.may_attack(&test, aim)
                    })
                };
                // Its own unit is no target, and an aim at a unit needs its team to see it.
                let attack = |aim: AttackAim| {
                    let seen = aim.unit().is_none_or(&sees);
                    match (aim.unit() == Some(id), armed(aim), seen) {
                        (true, ..) => Err(OrderDropCause::Itself),
                        (false, false, _) => Err(OrderDropCause::NoWeapon),
                        (false, true, false) => Err(OrderDropCause::Hidden),
                        (false, true, true) => Ok(UnitOrder::Attack { aim }),
                    }
                };
                let unit_order = match order.directive {
                    OrdersDirective::Attack { target } => attack(AttackAim::Enemy(target)),
                    OrdersDirective::ForceAttack { target } => attack(AttackAim::Forced(target)),
                    OrdersDirective::AttackGround {
                        at: GroundPoint { x, z },
                    } => {
                        let [x, z] = map.bounds.clamp_ground([x, z]);
                        attack(AttackAim::Ground(Vec3::new(x, Num::ZERO, z)))
                    }
                    OrdersDirective::Slot { slot, target } => {
                        let kind = slots
                            .and_then(|slots| slots.learned(slot))
                            .and_then(|held| held.kind_in(&book));
                        let hidden = matches!(target, ActionTarget::Unit(unit) if !sees(unit));
                        match (kind, target) {
                            _ if hidden => Err(OrderDropCause::Hidden),
                            (
                                Some(ActionKind::Cast | ActionKind::Train | ActionKind::Research),
                                _,
                            )
                            | (Some(ActionKind::Gather), ActionTarget::Unit(_))
                                if !usable(slot) =>
                            {
                                Err(OrderDropCause::Unusable)
                            }
                            (
                                Some(ActionKind::Cast | ActionKind::Train | ActionKind::Research),
                                _,
                            ) => Ok(UnitOrder::Slot { slot, target }),
                            (Some(ActionKind::Gather), ActionTarget::Unit(target)) => {
                                Ok(UnitOrder::Gather { slot, target })
                            }
                            _ => Err(OrderDropCause::SlotKind),
                        }
                    }
                    OrdersDirective::Build { slot, target } => {
                        let kind = slots
                            .and_then(|slots| slots.learned(slot))
                            .and_then(|held| held.kind_in(&book));
                        let hidden = matches!(target, BuildTarget::Site(site) if !sees(site));
                        match (kind == Some(ActionKind::Build), hidden) {
                            (false, _) => Err(OrderDropCause::NoBuild),
                            (true, true) => Err(OrderDropCause::Hidden),
                            (true, false) if !usable(slot) => Err(OrderDropCause::Unusable),
                            (true, false) => Ok(UnitOrder::Build { slot, target }),
                        }
                    }
                    OrdersDirective::Use { target } => sees(target)
                        .then_some(UnitOrder::Use { target })
                        .ok_or(OrderDropCause::Hidden),
                    OrdersDirective::Enter { target } => sees(target)
                        .then_some(UnitOrder::Enter { target })
                        .ok_or(OrderDropCause::Hidden),
                    // A rider is out of the world, which only its container's riders name.
                    OrdersDirective::Exit { rider } => Ok(UnitOrder::Exit { rider }),
                    OrdersDirective::Evacuate => Ok(UnitOrder::Evacuate),
                    OrdersDirective::Stop => Ok(UnitOrder::Stop),
                    OrdersDirective::Move { .. } | OrdersDirective::AttackMove { .. } => {
                        unreachable!("a walk was checked as a group")
                    }
                };
                match unit_order {
                    Ok(order) => {
                        checked.0.push((entity, order));
                        dropped.take();
                    }
                    Err(cause) => dropped.refuse(Some(id), cause),
                }
            }
        });
        dropped.close();
    }

    /// Gives each unit whose wind-down ended the order it holds, as its index takes it due, by
    /// tick, then stable id, as every order is given, and announces it, so a reset held marks its
    /// unit as one given at once does; a unit that died drops it, and one whose wind-down has not
    /// ended yet is due again the next tick.
    /// It runs before the tick's orders, so one of them comes after it, as the last order wins.
    pub(super) fn release_held(
        tick: Res<'_, SimTick>,
        map: Res<'_, MapBook>,
        mut units: Query<'_, '_, (OrderedUnit, Has<Dead>)>,
        (mut indexes, mut asks, mut goals, mut holds): (
            ProgressIndexes<'_>,
            ResMut<'_, DueIndex<Route>>,
            ResMut<'_, DueIndex<AttackMove>>,
            ResMut<'_, DueIndex<HeldOrder>>,
        ),
        mut due: Local<'_, Vec<DueUnit>>,
        mut commands: Commands<'_, '_>,
    ) {
        let now = tick.start();
        due.clear();
        holds.take_due(now, &mut due);
        for &DueUnit { id, entity } in &*due {
            let Ok((mut parts, dead)) = units.get_mut(entity) else {
                continue;
            };
            let Some(held) = parts.held.as_mut() else {
                continue;
            };
            let Some(order) = held.get() else {
                continue;
            };
            let until = parts
                .underway
                .as_deref()
                .and_then(ActionProgress::wind_down_until);
            if let Some(until) = until
                && !dead
            {
                holds.push(until.max(now.after(Ticks::ONE)), id, entity);
                continue;
            }
            held.drop_order();
            if dead {
                continue;
            }
            let mut dues = OrderDues {
                progress: indexes.of(id, entity),
                routes: UnitDues::new(&mut asks, id, entity),
                goals: UnitDues::new(&mut goals, id, entity),
                held: UnitDues::new(&mut holds, id, entity),
            };
            if let Some(given) = order.give(parts, &map.bounds, now, &mut dues) {
                commands.queue(move |world: &mut World| given.announce(world));
            }
        }
    }

    /// Applies the tick's checked player orders, in input order, each as every order applies, and
    /// announces each it gives, in the same order; a player orders no reset.
    pub(super) fn apply_player_orders(
        tick: Res<'_, SimTick>,
        map: Res<'_, MapBook>,
        mut checked: ResMut<'_, OrderQueue>,
        mut units: Query<'_, '_, OrderedUnit>,
        (mut indexes, mut asks, mut goals, mut holds): (
            ProgressIndexes<'_>,
            ResMut<'_, DueIndex<Route>>,
            ResMut<'_, DueIndex<AttackMove>>,
            ResMut<'_, DueIndex<HeldOrder>>,
        ),
        mut commands: Commands<'_, '_>,
    ) {
        let now = tick.start();
        for (entity, order) in checked.0.drain(..) {
            debug_assert_ne!(order, UnitOrder::Reset, "a player orders no reset");
            let parts = units.get_mut(entity).expect("a checked order's unit");
            let id = *parts.id;
            let mut dues = OrderDues {
                progress: indexes.of(id, entity),
                routes: UnitDues::new(&mut asks, id, entity),
                goals: UnitDues::new(&mut goals, id, entity),
                held: UnitDues::new(&mut holds, id, entity),
            };
            if let Some(given) = order.give(parts, &map.bounds, now, &mut dues) {
                commands.queue(move |world: &mut World| given.announce(world));
            }
        }
    }
}

impl Scratch for OrderQueue {
    fn installed(_: &Role) -> Option<Self> {
        Some(Self::default())
    }

    fn is_clear(&self) -> bool {
        self.0.is_empty()
    }
}
