use std::ops::Range;

use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Has, Without};
use bevy_ecs::system::Query;
use campfire_common::Tick;
use campfire_math::{Num, Vec3};
use campfire_sim::{Position, StableId};
use campfire_units::{Body, Dead, Layer, Leaving, Owner};
use campfire_values::Team;

use crate::body_index::BodyIndex;
use crate::crowd_costs::{CrowdCosts, CrowdWalls};
use crate::footing::Footing;
use crate::group_box::GroupBox;
use crate::party::Party;
use crate::pathing_grid::PathingGrid;
use crate::planned_legs::PlannedLegs;
use crate::progress::Progress;
use crate::route::{RouteFound, RouteMut};
use crate::route_budget::RouteBudget;
use crate::route_planner::held_area::HeldArea;
use crate::route_planner::{RoutePlanner, Walkable};
use crate::segment::Segment;
use crate::trampler::Trampler;
use crate::walker::Walker;

/// The parts of a unit the planning of its route reads and answers.
pub(crate) type Asking = (
    Entity,
    &'static StableId,
    &'static Position,
    RouteMut,
    (
        Option<&'static Body>,
        Has<Trampler>,
        Option<&'static Footing>,
        Option<&'static Owner>,
    ),
    Option<&'static Team>,
    &'static Progress,
    Option<&'static Leaving>,
);

/// The units whose routes the Move stage plans.
pub(crate) type AskingUnits<'w, 's> = Query<'w, 's, Asking, Without<Dead>>;

/// The asks of one tick's routes and the buffers that plan them, kept between ticks.
#[derive(Debug, Default)]
pub(crate) struct RouteAsks {
    /// The asks that wait, by the tick they were asked in, then by stable id, and whether the
    /// tick's plan answered each.
    waiting: Vec<Waiting>,
    /// The places in `waiting` of the asks of parties, by party and goal, then stable id.
    parties: Vec<u32>,
    /// The members of the party being planned, by stable id.
    members: Vec<PlanWalker>,
    /// The shared routes of the party being planned, one for each layer, one after another.
    shared: Vec<Vec3>,
    layers: Vec<SharedRoute>,
    /// The route being planned.
    waypoints: PlannedLegs,
    /// The cells of the unit the walker being planned passes through, which its price leaves out.
    excused: Vec<Range<usize>>,
}

/// A walker's ask for a route, as its unit stood when the plan read it: the tick it was first
/// asked in, the party whose route search it shares, if any, and the walker.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ask {
    pub(crate) tick: Tick,
    pub(crate) party: Option<Party>,
    pub(crate) member: PlanWalker,
}

/// An ask that waits, and whether the tick's plan answered it.
#[derive(Debug, Clone, Copy)]
struct Waiting {
    ask: Ask,
    answered: bool,
}

/// A walker a plan answers: its unit, where it stands, its kind of walker, its team and what
/// its route walls, which the crowd's price reads, its own goal, the unit it passes through, if
/// any, the one its walk goes into or the container that let it out, which the price leaves out,
/// and the area its routes are held to, if any.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PlanWalker {
    pub id: StableId,
    pub(crate) entity: Entity,
    pub position: Vec3,
    pub(crate) walker: Walker,
    pub(crate) team: Option<Team>,
    pub(crate) walls: CrowdWalls,
    pub(crate) goal: Vec3,
    pub(crate) ignores: Option<StableId>,
    pub(crate) area: Option<HeldArea>,
}

/// The route a party plans once for the members of one layer, for the walker it was searched for;
/// none for one that crosses a deck, which each member plans for itself.
#[derive(Debug, Clone)]
struct SharedRoute {
    layer: Layer,
    walker: Walker,
    waypoints: Option<Range<usize>>,
    reached: bool,
    through: bool,
}

/// What a route search reads, the crowd's costs among it, and the planner that does it.
#[derive(Debug)]
pub(crate) struct RouteSearch<'a> {
    pub(crate) grid: &'a PathingGrid,
    pub(crate) statics: &'a BodyIndex,
    pub(crate) crowd: Option<&'a CrowdCosts>,
    pub(crate) planner: &'a mut RoutePlanner,
    pub(crate) budget: &'a mut RouteBudget,
}

/// A route search for the party being planned.
#[derive(Debug)]
struct PartySearch<'s, 'a> {
    search: &'s mut RouteSearch<'a>,
    party: Party,
}

impl<'a> RouteSearch<'a> {
    /// What `member` may walk, priced by the crowd, walled as its `walls` says, but for the unit
    /// it passes through, whose cells it puts in `excused` (04-capabilities/navigation.md, A walker
    /// passes through the unit it walks into; 04-capabilities/navigation.md, A container stands
    /// still for the riders it lets out).
    fn walkable<'r>(
        &self,
        member: &'r PlanWalker,
        excused: &'r mut Vec<Range<usize>>,
    ) -> Walkable<'r>
    where
        'a: 'r,
    {
        let PlanWalker {
            walker,
            team,
            walls,
            ignores,
            ref area,
            ..
        } = *member;
        let crowd = self.crowd.and_then(|crowd| {
            let excused = ignores.and_then(|unit| crowd.excuse(unit, (walker, team), excused));
            Some(crowd.price(walker, team, walls)?.excusing(excused))
        });
        let walkable = Walkable::of(self.grid.clearance(walker), self.statics)
            .priced(crowd)
            .ignoring(ignores)
            .held_to(area.as_ref());
        walkable.across(self.grid.twin(walker))
    }
}

/// Whether the tick's planning goes on after a party.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Planning {
    Goes,
    Spent,
}

impl RouteAsks {
    /// Plans the routes of the asks `read` took, by the tick they were asked in, then by stable id,
    /// as the tick's work begins, until the planner of `search` did all the work a tick may: the
    /// route that meets that limit finishes, and the rest wait for the next tick. A party's
    /// members plan together as the turn of the first of them comes. With no search each route is
    /// the straight line to its goal. Each route goes to `answer`, with its member and whether it
    /// reaches the member's goal.
    pub(crate) fn plan(
        &mut self,
        search: Option<RouteSearch<'_>>,
        answer: &mut impl FnMut(PlanWalker, &PlannedLegs, RouteFound),
    ) {
        let Some(mut search) = search else {
            let line = RouteFound {
                reached: true,
                through: false,
            };
            for waiting in &self.waiting {
                let member = waiting.ask.member;
                self.waypoints.clear();
                self.waypoints.push(member.goal, member.walker.layer);
                answer(member, &self.waypoints, line);
            }
            return;
        };
        for index in 0..self.waiting.len() {
            let next = self.waiting[index];
            if next.answered {
                continue;
            }
            if search.budget.is_spent() {
                break;
            }
            let run = next.ask.party.map_or(0..0, |party| self.party_run(party));
            if run.len() < 2 {
                let member = next.ask.member;
                let walkable = search.walkable(&member, &mut self.excused);
                let outcome = search.planner.plan(
                    walkable,
                    member.position,
                    member.goal,
                    &mut self.waypoints,
                );
                search.budget.planned(outcome);
                answer(member, &self.waypoints, outcome.found());
                self.waiting[index].answered = true;
                continue;
            }
            if self.plan_party(&mut search, run, answer) == Planning::Spent {
                break;
            }
        }
    }

    /// Reads `asks`, those of one tick's plan, and the places of the parties' among them.
    pub(crate) fn read(&mut self, asks: impl IntoIterator<Item = Ask>) {
        self.waiting.clear();
        self.waiting.extend(asks.into_iter().map(|ask| Waiting {
            ask,
            answered: false,
        }));
        self.waiting
            .sort_unstable_by_key(|waiting| (waiting.ask.tick, waiting.ask.member.id));
        self.parties.clear();
        let place = |index: usize| u32::try_from(index).expect("asks fit a u32");
        self.parties.extend(
            (0..self.waiting.len())
                .filter(|&index| self.waiting[index].ask.party.is_some())
                .map(place),
        );
        let waiting = &self.waiting;
        self.parties.sort_unstable_by_key(|&index| {
            let ask = waiting[index as usize].ask;
            (ask.party.expect("an ask of a party").order(), ask.member.id)
        });
    }

    /// The range of `parties` that holds the asks of `party`.
    fn party_run(&self, party: Party) -> Range<usize> {
        let key = party.order();
        let of = |&index: &u32| {
            let ask = self.waiting[index as usize].ask;
            ask.party.expect("an ask of a party").order()
        };
        let start = self.parties.partition_point(|index| of(index) < key);
        let end = self.parties.partition_point(|index| of(index) <= key);
        start..end
    }

    /// Plans the routes of the party whose asks are `run` of `parties`, two at least, by stable
    /// id, and marks each it answers.
    fn plan_party(
        &mut self,
        search: &mut RouteSearch<'_>,
        run: Range<usize>,
        answer: &mut impl FnMut(PlanWalker, &PlannedLegs, RouteFound),
    ) -> Planning {
        let party = self.waiting[self.parties[run.start] as usize]
            .ask
            .party
            .expect("an ask of a party");
        self.members.clear();
        for &index in &self.parties[run.clone()] {
            self.members.push(self.waiting[index as usize].ask.member);
        }
        let mut answered = 0;
        let mut search = PartySearch { search, party };
        let planning = self.plan_members(&mut search, &mut |member, waypoints, found| {
            answered += 1;
            answer(member, waypoints, found);
        });
        for &index in &self.parties[run.start..run.start + answered] {
            self.waiting[index as usize].answered = true;
        }
        planning
    }

    /// Plans the routes of the party's members, which `members` holds: one search for each layer
    /// they move on, which each member then takes from the last waypoint it sees. After each
    /// search its first member's tests run; before each other member's, a spent tick stops, and
    /// the rest wait.
    fn plan_members(
        &mut self,
        search: &mut PartySearch<'_, '_>,
        answer: &mut impl FnMut(PlanWalker, &PlannedLegs, RouteFound),
    ) -> Planning {
        debug_assert!(self.members.len() >= 2);
        debug_assert!(self.members.is_sorted_by_key(|member| member.id));
        let center = GroupBox::of(self.members.iter().map(|member| member.position))
            .expect("a party has members")
            .center();
        self.shared.clear();
        self.layers.clear();
        for index in 0..self.members.len() {
            let member = self.members[index];
            let searched = !self
                .layers
                .iter()
                .any(|shared| shared.layer == member.walker.layer);
            if searched {
                self.search(search, member.walker.layer, center);
            } else if search.search.budget.is_spent() {
                return Planning::Spent;
            }
            self.follow(search, member, answer);
        }
        Planning::Goes
    }

    /// Plans the shared route of the members on `layer` to the party's goal, for the widest of
    /// their walkers, from the member of that walker nearest `center`, the lower stable id on a
    /// tie.
    fn search(&mut self, search: &mut PartySearch<'_, '_>, layer: Layer, center: [Num; 2]) {
        let on_layer = self
            .members
            .iter()
            .filter(|member| member.walker.layer == layer);
        let widest = on_layer
            .clone()
            .map(|member| member.walker)
            .max()
            .expect("a layer of a member");
        let squared = |value: Num| u128::from(value.to_bits().unsigned_abs()).pow(2);
        let distance =
            |position: Vec3| squared(position.x - center[0]) + squared(position.z - center[1]);
        let leader = on_layer
            .filter(|member| member.walker == widest)
            .min_by_key(|member| (distance(member.position), member.id))
            .expect("the widest walker is a member's");
        let goal = search.party.goal;
        let leader = PlanWalker {
            walker: widest,
            ..*leader
        };
        let walkable = search.search.walkable(&leader, &mut self.excused);
        let outcome =
            search
                .search
                .planner
                .plan(walkable, leader.position, goal, &mut self.waypoints);
        search.search.budget.planned(outcome);
        let start = self.shared.len();
        let crosses = self.waypoints.crosses();
        if !crosses {
            self.shared.extend_from_slice(self.waypoints.points());
        }
        self.layers.push(SharedRoute {
            layer,
            walker: widest,
            waypoints: (!crosses).then_some(start..self.shared.len()),
            reached: outcome.reached,
            through: outcome.through,
        });
    }

    /// Gives `member` its route from its layer's shared route: from the last waypoint whose
    /// straight line it passes by its own walker's test, the waypoints tested from the goal back,
    /// on to its own goal when the line to it from the waypoint before the party's goal passes,
    /// else to the party's goal, and whether its part of it goes through a unit of its team. A
    /// member that sees no waypoint plans its own route, and so does one for whom a route that
    /// stops short of the party's goal says nothing: a narrower walker, or one of another goal
    /// (04-capabilities/navigation.md, One command, one route).
    fn follow(
        &mut self,
        search: &mut PartySearch<'_, '_>,
        member: PlanWalker,
        answer: &mut impl FnMut(PlanWalker, &PlannedLegs, RouteFound),
    ) {
        let PartySearch { search, party } = search;
        let shared = self
            .layers
            .iter()
            .find(|shared| shared.layer == member.walker.layer)
            .expect("its layer's route was searched")
            .clone();
        let route = shared
            .waypoints
            .clone()
            .map_or(&[][..], |range| &self.shared[range]);
        let walkable = search.walkable(&member, &mut self.excused);
        let (planner, budget) = (&mut *search.planner, &mut *search.budget);
        let shares = shared.waypoints.is_some()
            && (shared.reached || (member.walker == shared.walker && member.goal == party.goal));
        let seen = (0..route.len()).rev().filter(|_| shares).find(|&at| {
            budget.take(planner.sees(walkable, Segment::new(member.position, route[at])))
        });
        let Some(first) = seen else {
            let outcome = planner.plan(walkable, member.position, member.goal, &mut self.waypoints);
            budget.planned(outcome);
            answer(member, &self.waypoints, outcome.found());
            return;
        };
        self.waypoints.clear();
        for &point in &route[first..] {
            self.waypoints.push(point, member.walker.layer);
        }
        let mut reached = shared.reached && member.goal == party.goal;
        if shared.reached && member.goal != party.goal {
            let before = match route.len() - first {
                1 => member.position,
                _ => route[route.len() - 2],
            };
            if budget.take(planner.sees(walkable, Segment::new(before, member.goal))) {
                self.waypoints.set_last(member.goal);
                reached = true;
            }
        }
        // Its part of the shared route goes through a unit of its team where a leg of it crosses a
        // cell one stands in, as the smoothing ends a line before such a cell but where the route
        // goes through it; the line to its first waypoint crosses none, as the member sees it.
        let through = shared.through
            && (self.waypoints.points().windows(2))
                .any(|leg| !budget.take(planner.sees(walkable, Segment::new(leg[0], leg[1]))));
        let found = RouteFound { reached, through };
        answer(member, &self.waypoints, found);
    }
}
