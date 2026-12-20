use std::ops::Range;

use bevy_ecs::change_detection::{DetectChanges, Ref};
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Has, With, Without};
use bevy_ecs::system::{Local, Query, Res, ResMut};
use campfire_common::Tick;
use campfire_math::Vec3;
use campfire_sim::{DueIndex, DueUnit, Position, Removals, SimTick, StableId, UnitDues};
use campfire_units::{Body, Dead, Destination, MoveStep, Owner};
use campfire_values::Team;

use crate::aside_depth::AsideDepth;
use crate::body_index::BodyIndex;
use crate::crowd_costs::{CrowdCosts, CrowdWalls};
use crate::footing::Footing;
use crate::held_areas::HeldAreas;
use crate::hemmed::Hemmed;
use crate::path_walker::PathWalker;
use crate::pathing_grid::PathingGrid;
use crate::progress::Progress;
use crate::route::{Route, RouteAsk, RouteMut};
use crate::route_asks::{Ask, AskingUnits, PlanWalker, RouteAsks, RouteSearch};
use crate::route_budget::RouteBudget;
use crate::route_planner::{RoutePlanner, Walkable};
use crate::segment::Segment;
use crate::trampler::Trampler;
use crate::walker::Walker;

/// The walkers' routes to their destinations: asked as they change, and planned.
#[derive(Debug)]
pub struct Routing;

impl Routing {
    /// Keeps each walker's route on its destination. A walker with a new destination asks for a
    /// route there, unless its route reaches its goal and the walker may go straight on from the
    /// waypoint before the last to the new one, past every static body, every cell the walls
    /// block it from and every cell its team's crowd prices, as a chaser after a target that moved:
    /// then only the last waypoint moves, and the walker's progress goes on toward it
    /// (04-capabilities/navigation.md, A route prices the units on it). A walk into a unit passes
    /// through that unit's cells, and once its route serves that walk, a new place of the unit it
    /// may not go straight on to asks again only when it lies more than a tenth of the walker's
    /// distance to it from the route's goal, keeping the walker's progress, as one walk
    /// (04-capabilities/navigation.md, A walk into a unit follows it).
    /// A walker with no destination forgets its route, unless it arrived short. A change of the
    /// static bodies asks the routes it changes as it is tracked, as `StaticTracking` says. A
    /// walker that asks or forgets its route forgets its progress. One on its path asks as one
    /// of its spawn group's party, to its goal. A walker's route follows from its destination and
    /// its route alone: so a run visits the walkers whose destination or route changed since its
    /// last, as a unit a predicting client predicts again counts its parts changed, and those that
    /// lived again, `returned`, a buffer it keeps, whose parts kept their ticks while dead.
    pub(super) fn route_units(
        tick: Res<'_, SimTick>,
        statics: Res<'_, BodyIndex>,
        (grid, crowd): (Option<Res<'_, PathingGrid>>, Option<Res<'_, CrowdCosts>>),
        mut units: Query<
            '_,
            '_,
            (
                (Entity, &StableId),
                &Position,
                Ref<'_, Destination>,
                RouteMut,
                (&mut Progress, &mut AsideDepth, &mut Hemmed),
                (
                    Option<&Body>,
                    Option<&Team>,
                    Has<Trampler>,
                    Option<&Footing>,
                    Option<&Owner>,
                ),
                Option<&PathWalker>,
            ),
            (With<MoveStep>, Without<Dead>),
        >,
        areas: HeldAreas<'_, '_>,
        (mut lived, mut returned): (Removals<'_, '_, Dead>, Local<'_, Vec<Entity>>),
        (mut asks, mut excused): (ResMut<'_, DueIndex<Route>>, Local<'_, Vec<Range<usize>>>),
    ) {
        let now = tick.start();
        returned.clear();
        returned.extend(lived.read());
        returned.sort_unstable();
        for (
            (entity, &id),
            &at,
            destination,
            mut route,
            (mut progress, mut depth, mut hemmed),
            (body, team, tramples, footing, owner),
            path,
        ) in &mut units
        {
            let changed = destination.is_changed() || route.is_changed();
            if !(changed || returned.binary_search(&entity).is_ok()) {
                continue;
            }
            let walker = Walker::walking(body, tramples, footing);
            match destination.goal() {
                None if route.read().is_arrived_short() => {}
                None => {
                    if route.goal().is_some() {
                        route.clear();
                        progress.restart();
                    }
                }
                Some(goal) if route.walk_goal() == Some(goal) => {}
                Some(goal) => {
                    // A destination a step aside did not give, as it gives its route's goal with
                    // it, is a walk of the unit's own.
                    AsideDepth::set(&mut depth, AsideDepth::default());
                    Hemmed::free(&mut hemmed);
                    let from = match route.read().ahead() {
                        [.., before, _] => Some(*before),
                        [_] => Some(at.get()),
                        [] => None,
                    };
                    let straight = from.filter(|_| route.is_reached() && route.asked().is_none());
                    let mut blocks = |from| {
                        grid.as_ref().is_some_and(|grid| {
                            let area = areas.of(grid.grid(), owner);
                            let price = crowd.as_deref().and_then(|crowd| {
                                let excused = goal.unit().and_then(|unit| {
                                    crowd.excuse(unit, (walker, team.copied()), &mut excused)
                                });
                                let price = crowd.price(walker, team.copied(), CrowdWalls::Priced);
                                Some(price?.excusing(excused))
                            });
                            let walkable = Walkable::of(grid.clearance(walker), &statics)
                                .priced(price)
                                .ignoring(goal.unit())
                                .held_to(area.as_ref());
                            walkable.blocks(Segment::new(from, goal.at()))
                        })
                    };
                    // A route that arrived short of the unit's last place serves no walk on.
                    let follows = goal.unit().is_some()
                        && route.unit() == goal.unit()
                        && !route.read().is_arrived_short();
                    let dues = &mut UnitDues::new(&mut asks, id, entity);
                    let ask = RouteAsk {
                        goal,
                        tick: now,
                        party: path.and_then(|path| path.party(goal.at())),
                    };
                    if let Some(from) = straight
                        && !blocks(from)
                    {
                        let moved = route.read().ahead().last().copied();
                        route.move_goal(goal);
                        if let Some(moved) = moved {
                            progress.goal_moved(moved, goal.at());
                        }
                    } else if follows {
                        let planned = route.goal().expect("a route that serves a walk");
                        if !Self::near_enough(at.get(), planned, goal.at()) {
                            route.ask_keeping(ask, dues);
                        }
                    } else {
                        route.ask(ask, &mut progress, dues);
                    }
                }
            }
        }
    }

    /// Whether a route planned to `planned` still serves a walker at `at` bound for `goal`: the
    /// two lie at most a tenth of the walker's distance to `goal` apart, as Zero Hour's
    /// `isSamePosition` keeps a path to a goal object that moved (04-capabilities/navigation.md, A
    /// walk into a unit follows it).
    const fn near_enough(at: Vec3, planned: Vec3, goal: Vec3) -> bool {
        // Offsets within the world's bound square below 2⁹², and a hundred times that fits.
        let moved = goal.ground_offset(planned).length_squared_bits();
        let distance = goal.ground_offset(at).length_squared_bits();
        100 * moved <= distance
    }

    /// Plans the asked routes as the tick's work begins, as `RouteAsks::plan` says, and gives
    /// each unit the route planned for it. Every tick reads the asks of the walkers the index of
    /// the asks holds into `asks`, buffers it keeps, and forgets each answered, or whose ask
    /// ended or that is gone.
    pub(super) fn plan_routes(
        (grid, statics, crowd): (
            Option<Res<'_, PathingGrid>>,
            Res<'_, BodyIndex>,
            Option<Res<'_, CrowdCosts>>,
        ),
        mut planner: Option<(ResMut<'_, RoutePlanner>, ResMut<'_, RouteBudget>)>,
        (mut units, areas): (AskingUnits<'_, '_>, HeldAreas<'_, '_>),
        (mut asks, mut index, mut held): (
            Local<'_, RouteAsks>,
            ResMut<'_, DueIndex<Route>>,
            Local<'_, Vec<DueUnit>>,
        ),
    ) {
        held.clear();
        index.peek_due(Tick::ZERO, &mut held);
        held.retain(|unit| {
            let asking = units
                .get(unit.entity)
                .is_ok_and(|(.., route, _, _, _, _)| route.asked().is_some());
            if !asking {
                index.forget(unit.entity);
            }
            asking
        });
        asks.read(held.iter().map(|&DueUnit { id, entity }| {
            let (_, _, &at, route, (body, tramples, footing, owner), team, progress, leaving) =
                units.get(entity).expect("a walker that asks");
            // A stuck walker's route walls the friends hemmed in and the units of other teams, as
            // one of them may be what holds it (04-capabilities/navigation.md, A friend that
            // cannot yield is firm, and a stuck walker's route walls it;
            // 04-capabilities/navigation.md, A stuck walker's route walls the units of other teams
            // that stand).
            let walls = if progress.asked_stuck() {
                CrowdWalls::Stuck
            } else {
                CrowdWalls::Priced
            };
            Ask {
                tick: route.asked().expect("a walker that asks"),
                party: route.party(),
                member: PlanWalker {
                    id,
                    entity,
                    position: at.get(),
                    walker: Walker::walking(body, tramples, footing),
                    team: team.copied(),
                    walls,
                    goal: route.goal().expect("a unit that asked a route has a goal"),
                    ignores: route.unit().or_else(|| leaving?.container()),
                    area: grid
                        .as_deref()
                        .and_then(|grid| areas.of(grid.grid(), owner)),
                },
            }
        }));
        let search = grid
            .as_deref()
            .zip(planner.as_mut())
            .map(|(grid, (planner, budget))| RouteSearch {
                grid,
                statics: &statics,
                crowd: crowd.as_deref(),
                planner,
                budget,
            });
        asks.plan(search, &mut |member, waypoints, found| {
            let units = units.get_mut(member.entity);
            let (.., mut route, _, _, _, _) = units.expect("a unit read this tick");
            route.answer(member.position, waypoints, found);
            index.forget(member.entity);
        });
    }
}

#[cfg(test)]
mod tests {
    use campfire_math::Num;

    use super::*;

    #[test]
    fn a_route_serves_a_goal_that_moved_at_most_a_tenth_of_the_walkers_distance() {
        // A walker at the origin, a goal 10 m off along x: a route planned to a point 1 m from
        // the goal, a tenth of 10 m, serves it, either way along or across; a bit past 1 m, or
        // 1 m from a goal 9 m off, does not.
        let goal = Vec3::from((10, 0, 0));
        let bit = Num::from_bits(1);
        for planned in [
            Vec3::from((11, 0, 0)),
            Vec3::from((10, 0, 1)),
            Vec3::from((9, 0, 0)),
        ] {
            assert!(
                Routing::near_enough(Vec3::ZERO, planned, goal),
                "{planned:?}"
            );
        }
        let past = Vec3::new(Num::int(11) + bit, Num::ZERO, Num::ZERO);
        assert!(!Routing::near_enough(Vec3::ZERO, past, goal));
        assert!(!Routing::near_enough(
            Vec3::from((1, 0, 0)),
            Vec3::from((11, 0, 0)),
            goal
        ));
    }
}
