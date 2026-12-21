use bevy_ecs::entity::Entity;
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::query::{Allow, Has, With, Without};
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy_ecs::world::World;
use campfire_actions::{
    ActionBook, ActionKind, ActionProgress, ActionSlots, ActionTarget, AttackAim, BarredOrder,
    PlayerBars, ProgressIndexes, TargetTest, Targets, UnitCommand,
};
use campfire_common::Ticks;
use campfire_declarations::{ById, Role, Scratch};
use campfire_geometry::Metric;
use campfire_math::{Num, Vec3};
use campfire_navigation::{Altitude, PartyKey, Route};
use campfire_players::{CommandSource, DroppedOrders, OrderedUnits, PlayerRows, TickCommands};
use campfire_sim::{DueIndex, DueUnit, EntityIndex, Position, SimTick, UnitDues, Unpredicted};
use campfire_units::{
    AimOnly, Body, BuildTarget, Dead, Destination, FiringRider, FiringRiders, GroundPoint, MapBook,
    MoveStep, Owner, PlayArea, RegionBook, TieDriver,
};
use campfire_values::{TagSet, Team, UnitTags, UnitType};
use campfire_vision::{SeenTargets, TeamSight, Watch};

use crate::acquire::Acquire;
use crate::attack_move::AttackMove;
use crate::beacon_book::BeaconBook;
use crate::beacons::{BeaconQueue, Beacons};
use crate::formation::{Formation, FormationKey};
use crate::group_offset_book::GroupOffsetBook;
use crate::guard::GuardSpan;
use crate::guard_book::GuardBook;
use crate::hunt_book::HuntBook;
use crate::order_drop_cause::OrderDropCause;
use crate::order_group::{GroupGoal, GroupOrder, GroupWalk, Mover, OrderGroup};
use crate::orders_directive::OrdersDirective;
use crate::resetting::Resetting;
use crate::scatter_book::ScatterBook;
use crate::stance_book::StanceBook;
use crate::unit_order::{HeldOrder, OrderDues, OrderedUnit, UnitOrder};
use crate::wander_book::WanderBook;
use crate::waypoints::Waypoints;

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
    Walking,
    &'static UnitType,
    Option<&'static FiringRiders>,
);

/// The parts of a rider that fires from its container that an attack passed to it checks.
type Gunner = (
    &'static Team,
    &'static ActionSlots,
    Option<&'static UnitTags>,
    Option<&'static Owner>,
);

/// The parts of a walking unit a group's order reads.
type Walking = (
    Option<&'static MoveStep>,
    Has<Altitude>,
    Option<&'static Body>,
    Option<&'static Formation>,
    Option<&'static Waypoints>,
);

/// The orders of `orders` among the tick's inputs: each unit's checked, then applied.
#[derive(Debug)]
pub struct UnitOrders;

impl UnitOrders {
    /// Checks each order of the tick, in input order, so a later order in the tick wins, for each
    /// of its units, by stable id. An order to a unit its player does not control, that is dead or
    /// resets, is dropped, and so are a move of a unit that does not walk nor drive the units
    /// tied to it, any order but a move of a unit its player commands only by aims, an attack on
    /// a unit that is not a living enemy or that none of its weapons selects, a forced attack on
    /// any unit but a living one other than itself, or at a point, that none of its weapons selects
    /// (04-capabilities/combat.md, A forced attack regards its target as an enemy), a slot's action
    /// of a kind other than a cast, a train or a gather, a gather at no unit, a build of a slot
    /// that holds none, and a player's order whose unit target its player's vision group does not
    /// see: a client can send anything. A move of a driver that walks not, or of a unit that aims
    /// only, is an aim, alone. A use goes on to `interaction`, which drops one by a unit with no
    /// use slot or that the object's users do not select. A move, an attack-move, a waypoint, a
    /// scatter or a formation goes to the units that walk as a group, as `OrderGroup` orders it, a
    /// scatter of a mode of no `[scatter]` to none. An attack of a container goes to each of its
    /// player's riders that fire from it and whose weapons select its aim too, and to the container
    /// only when its own do, as Zero Hour's `TransportAIUpdate` passes its attack to its riders
    /// (04-capabilities/interaction.md, A container's attack is its riders'). A beacon's place goes
    /// to its player, whose beacons, standing and placed before in the tick, are fewer than the
    /// mode's most, and its removal to each of its units that holds the beacon's tag; a mode of no
    /// `[beacons]` drops both, and a match that computes no state places and removes none
    /// (04-capabilities/control.md, Beacons). A player's order of an action or a command it is
    /// barred from is dropped (04-capabilities/actions.md, A player may be barred from an action).
    /// Each drop goes in `dropped`, with its cause.
    pub(super) fn check_player_orders<S: TeamSight>(
        (tick, (map, regions, areas), (scatter, offset), (guard, hunt, wander), beacon): (
            Res<'_, SimTick>,
            (
                Res<'_, MapBook>,
                Res<'_, RegionBook>,
                Query<'_, '_, &PlayArea, Allow<Unpredicted>>,
            ),
            (Res<'_, ScatterBook>, Res<'_, GroupOffsetBook>),
            (Res<'_, GuardBook>, Res<'_, HuntBook>, Res<'_, WanderBook>),
            Res<'_, BeaconBook>,
        ),
        (mut orders, bars): (
            TickCommands<'_, '_, OrdersDirective>,
            PlayerRows<'_, '_, PlayerBars>,
        ),
        (book, scans, watches, index): (
            Res<'_, ActionBook>,
            Res<'_, ById<UnitType, Acquire>>,
            Option<Res<'_, ById<UnitType, Watch>>>,
            Res<'_, EntityIndex>,
        ),
        (targets, visible): (Targets<'_, '_, S>, SeenTargets<'_, '_, S>),
        (units, gunners, drivers, aimers): (
            OrderedUnits<'_, '_, Commanded, (Without<Dead>, Without<Resetting>)>,
            Query<'_, '_, Gunner, (Allow<Disabled>, With<FiringRider>, Without<Dead>)>,
            Query<'_, '_, (), With<TieDriver>>,
            Query<'_, '_, (), With<AimOnly>>,
        ),
        (mut checked, mut dropped, mut beacons, owned): (
            ResMut<'_, OrderQueue>,
            ResMut<'_, DroppedOrders<OrderDropCause>>,
            Option<ResMut<'_, BeaconQueue>>,
            Query<'_, '_, (&Owner, &UnitType), Without<Dead>>,
        ),
        (mut group, mut standing): (Local<'_, OrderGroup>, Local<'_, Vec<usize>>),
    ) {
        debug_assert!(checked.is_clear(), "the last tick applied its orders");
        // Each player's units of the beacons' type, by its slot, counted at the tick's first order
        // of a beacon: no order of the tick spawns or kills one.
        let mut counted = false;
        let now = tick.start();
        dropped.start(now);
        orders.for_each(|order| {
            dropped.open(order.player_slot, order.number);
            let beaconed = matches!(
                order.directive,
                OrdersDirective::PlaceBeacon { .. } | OrdersDirective::RemoveBeacon
            );
            if beaconed && beacon.0.is_none() {
                dropped.refuse(None, OrderDropCause::NoRule);
                return;
            }
            if let (OrdersDirective::PlaceBeacon { at }, Some(rule)) = (order.directive, beacon.0) {
                let Some(beacons) = beacons.as_deref_mut() else {
                    dropped.take();
                    return;
                };
                if !counted {
                    standing.clear();
                    for (owner, _) in owned.iter().filter(|&(_, &of)| of == rule.unit) {
                        let at = owner.player_slot().index();
                        if standing.len() <= at {
                            standing.resize(at + 1, 0);
                        }
                        standing[at] += 1;
                    }
                    counted = true;
                }
                let player = order.player_slot;
                let stands = standing.get(player.index()).copied().unwrap_or(0);
                if stands + beacons.placed_by(player) >= usize::from(rule.most.get()) {
                    dropped.refuse(None, OrderDropCause::TooManyBeacons);
                } else {
                    beacons.place(player, at, &map);
                    dropped.take();
                }
                return;
            }
            let mut controlled = units.controlled(&order).peekable();
            if controlled.peek().is_none() {
                dropped.refuse(None, OrderDropCause::NoUnit);
                return;
            }
            let player_bars = bars.of_player_slot(order.player_slot);
            let key = PartyKey::Order {
                tick: now,
                player_slot: order.player_slot,
                number: order.number,
            };
            let goal = |to| GroupGoal {
                to,
                offset_radii: offset.0,
            };
            let grouped = match order.directive {
                OrdersDirective::Move { to } => Some(GroupOrder::Walk {
                    goal: goal(to),
                    walk: GroupWalk::Move,
                }),
                OrdersDirective::AttackMove { to } => Some(GroupOrder::Walk {
                    goal: goal(to),
                    walk: GroupWalk::AttackMove,
                }),
                OrdersDirective::Waypoint { to } => Some(GroupOrder::Waypoint { goal: goal(to) }),
                OrdersDirective::Scatter => {
                    let Some(radii) = scatter.0 else {
                        dropped.refuse(None, OrderDropCause::NoRule);
                        return;
                    };
                    Some(GroupOrder::Scatter { radii })
                }
                OrdersDirective::Formation => Some(GroupOrder::Formation {
                    key: FormationKey {
                        tick: now,
                        player_slot: order.player_slot,
                        number: order.number,
                    },
                }),
                _ => None,
            };
            if let Some(grouped) = grouped {
                group.clear();
                let attack_moves = matches!(
                    grouped,
                    GroupOrder::Walk {
                        walk: GroupWalk::AttackMove,
                        ..
                    }
                );
                for (id, entity, (_, &at, walks, _, _, walking, &unit_type, _)) in controlled {
                    let command = BarredOrder::Command(UnitCommand::AttackMove);
                    if attack_moves
                        && player_bars
                            .is_some_and(|bars| bars.refuses(order.source, unit_type, command))
                    {
                        dropped.refuse(Some(id), OrderDropCause::Barred);
                        continue;
                    }
                    let (step, flies, body, formation, path) = walking;
                    // A move of a unit that walks not but drives the units tied to it, or of one
                    // its player commands only by aims, is an aim, alone, and any other order of
                    // the latter drops (04-capabilities/production.md, A tied unit may be driven;
                    // 04-capabilities/airfields.md, A unit may aim only).
                    let aims = aimers.contains(entity);
                    match grouped {
                        GroupOrder::Walk {
                            goal:
                                GroupGoal {
                                    to: GroundPoint { x, z },
                                    ..
                                },
                            walk: GroupWalk::Move,
                        } if aims || !walks && drivers.contains(entity) => {
                            checked.0.push((entity, UnitOrder::Aim { x, z }));
                            dropped.take();
                            continue;
                        }
                        _ if aims => {
                            dropped.refuse(Some(id), OrderDropCause::AimOnly);
                            continue;
                        }
                        _ if walks => {}
                        _ => {
                            dropped.refuse(Some(id), OrderDropCause::NoWalker);
                            continue;
                        }
                    }
                    group.push(Mover {
                        id,
                        entity,
                        position: at.get(),
                        step: step.map_or(Num::ZERO, |step| step.get()),
                        flies,
                        radius: body.and_then(|body| body.radius()).unwrap_or(Num::ZERO),
                        formation: formation.and_then(|formation| formation.get()),
                        path: path.and_then(Waypoints::path).map(<[Vec3]>::len),
                    });
                }
                // A player's walk goes within the play area, as Zero Hour's
                // `clampWaypointPosition` keeps a group's goal in the active boundary; the mode's
                // within the map (04-capabilities/navigation.md, A person's routes stay in the
                // play area).
                let area = areas
                    .single()
                    .ok()
                    .filter(|_| order.source != CommandSource::Mode);
                let bounds = area.map_or(map.bounds, PlayArea::bounds);
                if !group.is_empty() {
                    group.order(grouped, key, bounds, &mut checked.0, &mut dropped);
                }
                return;
            }
            if S::PREDICTS && order.directive.is_servers() {
                return;
            }
            let ruled = match order.directive {
                OrdersDirective::Guard { .. } | OrdersDirective::GuardRegion { .. } => {
                    guard.0.is_some()
                }
                OrdersDirective::Hunt | OrdersDirective::HuntRegion { .. } => hunt.0.is_some(),
                OrdersDirective::Wander => wander.0.is_some(),
                _ => true,
            };
            if !ruled {
                dropped.refuse(None, OrderDropCause::NoRule);
                return;
            }
            // A client can send a region past the map's.
            let region = match order.directive {
                OrdersDirective::GuardRegion { region, .. }
                | OrdersDirective::HuntRegion { region } => {
                    let region = regions.get(region);
                    if region.is_none() {
                        dropped.refuse(None, OrderDropCause::NoRegion);
                        return;
                    }
                    region
                }
                _ => None,
            };
            // A guard's ranges scale its type's watch, which every role's books hold.
            let watches = |unit_type| {
                watches
                    .as_ref()
                    .is_some_and(|watches| watches.get(unit_type).is_some())
            };
            let player = order.player_slot;
            // Where an order of a unit at `unit` that names the point `[x, z]` aims: at the point
            // of the bounds nearest it, on the deck over it or the ground, or in 3D space at the
            // unit's height (04-capabilities/combat.md, A shot meets the deck over its point).
            let aim_at = |point: [Num; 2], unit: Vec3| {
                let [x, z] = map.bounds.clamp_ground(point);
                match targets.metric() {
                    Metric::Planar => targets.decks().surface(targets.ground(), [x, z]),
                    Metric::Spatial => Vec3::new(x, unit.y, z),
                }
            };
            for (id, entity, (team, &at, walks, slots, tags, _, &unit_type, firing)) in controlled {
                if aimers.contains(entity) {
                    dropped.refuse(Some(id), OrderDropCause::AimOnly);
                    continue;
                }
                // The mode's order needs no sight of its target (04-capabilities/control.md, A
                // mode's order sees what the server holds).
                let sees = |target| {
                    order.source == CommandSource::Mode
                        || team.is_some_and(|&team| visible.sees(team, target))
                };
                let ordered = match order.directive {
                    OrdersDirective::Slot { slot, .. } | OrdersDirective::Build { slot, .. } => {
                        let held = slots.and_then(|slots| slots.slot(slot));
                        held.and_then(|held| held.action).map(BarredOrder::Action)
                    }
                    OrdersDirective::Guard { .. } | OrdersDirective::GuardRegion { .. } => {
                        Some(BarredOrder::Command(UnitCommand::Guard))
                    }
                    _ => None,
                };
                let refused = ordered
                    .zip(player_bars)
                    .is_some_and(|(ordered, bars)| bars.refuses(order.source, unit_type, ordered));
                if refused {
                    dropped.refuse(Some(id), OrderDropCause::Barred);
                    continue;
                }
                let holder = tags.map_or(TagSet::NONE, |tags| tags.tags);
                if order.directive == OrdersDirective::RemoveBeacon {
                    match beacons.as_deref_mut() {
                        _ if !holder.contains(Beacons::TAG.tag()) => {
                            dropped.refuse(Some(id), OrderDropCause::NoBeacon);
                        }
                        Some(beacons) => {
                            beacons.remove(entity);
                            dropped.take();
                        }
                        None => dropped.take(),
                    }
                    continue;
                }
                let usable = |slot| slots.is_some_and(|slots| slots.usable(&book, slot, holder));
                let may = |team, slots: &ActionSlots, tags: TagSet, aim| {
                    let test = TargetTest {
                        book: &book,
                        targets: &targets,
                        team,
                        tags,
                    };
                    slots.may_attack(&test, aim)
                };
                let armed = |aim| {
                    team.zip(slots)
                        .is_some_and(|(&team, slots)| may(team, slots, holder, aim))
                };
                let passed = |aim| {
                    let riders = firing.into_iter().flat_map(FiringRiders::iter);
                    riders
                        .filter_map(|rider| index.get(rider))
                        .filter(move |&at| {
                            gunners.get(at).is_ok_and(|(&team, slots, tags, owner)| {
                                let tags = tags.map_or(TagSet::NONE, |tags| tags.tags);
                                owner.is_some_and(|owner| owner.player_slot() == player)
                                    && may(team, slots, tags, aim)
                            })
                        })
                };
                // Its own unit is no target, and an aim at a unit needs its team to see it.
                let attack = |aim: AttackAim| {
                    let seen = aim.unit().is_none_or(&sees);
                    let fires = armed(aim) || passed(aim).next().is_some();
                    match (aim.unit() == Some(id), fires, seen) {
                        (true, ..) => Err(OrderDropCause::Itself),
                        (false, false, _) => Err(OrderDropCause::NoWeapon),
                        (false, true, false) => Err(OrderDropCause::Hidden),
                        (false, true, true) => Ok(UnitOrder::Attack { aim }),
                    }
                };
                let guards = |[x, z]: [Num; 2], targets, span| {
                    match (walks, scans.get(unit_type).is_some() && watches(unit_type)) {
                        (false, _) => Err(OrderDropCause::NoWalker),
                        // With no target to ever take, its guard is the walk to its point
                        // (04-capabilities/control.md, A guard that can take nothing walks to its
                        // point).
                        (true, false) => Ok(UnitOrder::Move {
                            x,
                            z,
                            party: None,
                            pace: None,
                        }),
                        (true, true) => Ok(UnitOrder::Guard {
                            x,
                            z,
                            targets,
                            span,
                        }),
                    }
                };
                let hunts = |region| match (walks, scans.get(unit_type).is_some()) {
                    (false, _) => Err(OrderDropCause::NoWalker),
                    (true, false) => Err(OrderDropCause::NoScan),
                    (true, true) => Ok(UnitOrder::Hunt { region }),
                };
                let unit_order = match order.directive {
                    OrdersDirective::Attack { target } => attack(AttackAim::Enemy(target)),
                    OrdersDirective::ForceAttack { target } => attack(AttackAim::Forced(target)),
                    OrdersDirective::AttackGround {
                        at: GroundPoint { x, z },
                    } => attack(AttackAim::Ground(aim_at([x, z], at.get()))),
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
                            ) => Ok(UnitOrder::Slot {
                                slot,
                                target: match target {
                                    ActionTarget::Point(point) => {
                                        let point = [point.x, point.z];
                                        ActionTarget::Point(aim_at(point, at.get()))
                                    }
                                    target => target,
                                },
                            }),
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
                    OrdersDirective::Guard {
                        at: GroundPoint { x, z },
                        targets,
                    } => guards([x, z], targets, GuardSpan::Ranges),
                    OrdersDirective::GuardRegion {
                        region: id,
                        targets,
                    } => {
                        let middle = region.expect("the region was checked").center();
                        guards([middle.x, middle.z], targets, GuardSpan::Region(id))
                    }
                    OrdersDirective::Hunt => hunts(None),
                    OrdersDirective::HuntRegion { region } => hunts(Some(region)),
                    OrdersDirective::Wander => walks
                        .then_some(UnitOrder::Wander)
                        .ok_or(OrderDropCause::NoWalker),
                    OrdersDirective::Use { target } => sees(target)
                        .then_some(UnitOrder::Use { target })
                        .ok_or(OrderDropCause::Hidden),
                    OrdersDirective::Repair { target } => sees(target)
                        .then_some(UnitOrder::Repair { target })
                        .ok_or(OrderDropCause::Hidden),
                    OrdersDirective::Dock { target } => sees(target)
                        .then_some(UnitOrder::Dock { target })
                        .ok_or(OrderDropCause::Hidden),
                    OrdersDirective::Enter { target } => sees(target)
                        .then_some(UnitOrder::Enter { target })
                        .ok_or(OrderDropCause::Hidden),
                    // A rider is out of the world, which only its container's riders name.
                    OrdersDirective::Exit { rider } => Ok(UnitOrder::Exit { rider }),
                    OrdersDirective::Evacuate => Ok(UnitOrder::Evacuate),
                    OrdersDirective::Stop => Ok(UnitOrder::Stop),
                    OrdersDirective::Move { .. }
                    | OrdersDirective::AttackMove { .. }
                    | OrdersDirective::Waypoint { .. }
                    | OrdersDirective::Scatter
                    | OrdersDirective::Formation => {
                        unreachable!("a group's order was checked as a group")
                    }
                    OrdersDirective::PlaceBeacon { .. } | OrdersDirective::RemoveBeacon => {
                        unreachable!("a beacon's order was checked apart")
                    }
                };
                match unit_order {
                    Ok(given @ UnitOrder::Attack { aim }) => {
                        if armed(aim) {
                            checked.0.push((entity, given));
                        }
                        checked.0.extend(passed(aim).map(|rider| (rider, given)));
                        dropped.take();
                    }
                    Ok(given) => {
                        checked.0.push((entity, given));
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
        (mut indexes, mut asks, mut goals, mut holds, mut paths): (
            ProgressIndexes<'_>,
            ResMut<'_, DueIndex<Route>>,
            ResMut<'_, DueIndex<AttackMove>>,
            ResMut<'_, DueIndex<HeldOrder>>,
            ResMut<'_, DueIndex<Waypoints>>,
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
                paths: UnitDues::new(&mut paths, id, entity),
            };
            if let Some(given) = order.give(parts, &map.bounds, now, &mut dues) {
                commands.queue(move |world: &mut World| given.announce(world));
            }
        }
    }

    /// Applies the tick's checked player orders, in input order, each as every order applies, as
    /// its unit's stance holds it, and announces each it gives, in the same order, a rider's that
    /// fires from its container too; a player orders no reset.
    pub(super) fn apply_player_orders(
        (tick, map, stances): (Res<'_, SimTick>, Res<'_, MapBook>, Res<'_, StanceBook>),
        mut checked: ResMut<'_, OrderQueue>,
        mut units: Query<'_, '_, OrderedUnit, Allow<Disabled>>,
        (mut indexes, mut asks, mut goals, mut holds, mut paths): (
            ProgressIndexes<'_>,
            ResMut<'_, DueIndex<Route>>,
            ResMut<'_, DueIndex<AttackMove>>,
            ResMut<'_, DueIndex<HeldOrder>>,
            ResMut<'_, DueIndex<Waypoints>>,
        ),
        mut commands: Commands<'_, '_>,
    ) {
        let now = tick.start();
        for (entity, order) in checked.0.drain(..) {
            debug_assert_ne!(order, UnitOrder::Reset, "a player orders no reset");
            let parts = units.get_mut(entity).expect("a checked order's unit");
            let stance = stances.of_unit(parts.stance, parts.owner);
            let order = order.held(stance, parts.waypoints.as_deref());
            let id = *parts.id;
            let mut dues = OrderDues {
                progress: indexes.of(id, entity),
                routes: UnitDues::new(&mut asks, id, entity),
                goals: UnitDues::new(&mut goals, id, entity),
                held: UnitDues::new(&mut holds, id, entity),
                paths: UnitDues::new(&mut paths, id, entity),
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
