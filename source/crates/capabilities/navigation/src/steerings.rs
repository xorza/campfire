use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Allow, Has, With, Without};
use bevy_ecs::system::{If, Local, ParamSet, Query, Res, ResMut};
use campfire_actions::ActionProgress;
use campfire_declarations::{ById, RoleForm};
use campfire_math::{Num, Vec3};
use campfire_players::OnMatch;
use campfire_sim::{
    DueIndex, EntityIndex, Keyed, MatchRate, Ordered, Position, SimTick, StableId, UnitDues,
    Unpredicted,
};
use campfire_units::{
    AtWork, Body, Dead, Destination, Facing, FlightGoal, ForcedMove, Leaving, MoveStep, StatusTags,
    WalkGoal,
};
use campfire_values::{Motion, Relations, TagSet, Team, UnitTags, UnitType};

use crate::altitude::Altitude;
use crate::arrived_at::ArrivedAt;
use crate::aside_depth::AsideDepth;
use crate::body_index::{BodyIndex, IndexedBody};
use crate::braked_step::BrakedStep;
use crate::crowd_book::CrowdBook;
use crate::crowd_costs::{CrowdCosts, Stamp, Standing};
use crate::crush_spec::CrushSpec;
use crate::footing::Footing;
use crate::hemmed::Hemmed;
use crate::movement_model::MovementModel;
use crate::pathing_grid::PathingGrid;
use crate::progress::Progress;
use crate::route::{Route, RouteAsk, RouteMut};
use crate::route_budget::RouteBudget;
use crate::route_planner::{Passage, RoutePlanner, Short, Walkable, Window};
use crate::stalled_walkers::StalledWalkers;
use crate::steering::{Aside, AsidePlace, Friends, MovedBy, Steered, Steering, TickBody, Unmoved};
use crate::trampler::Trampler;
use crate::unit_navigation_data::UnitNavigationData;
use crate::walker::Walker;
use crate::zero_hour::zero_hour_drive::ZeroHourDrive;

use crate::walking::Walking;

/// The bodies steering reads each tick: the living units that walk or may, a client's held ones
/// among them, each with its team, its destination, its tags, and what it has under way.
type SteerBodies<'w, 's> = Query<
    'w,
    's,
    (
        (
            &'static StableId,
            &'static Position,
            &'static Body,
            Option<&'static Team>,
            Option<&'static UnitType>,
        ),
        Option<&'static Destination>,
        Option<&'static UnitTags>,
        (
            Option<&'static ActionProgress>,
            Option<&'static AtWork>,
            &'static ArrivedAt,
            &'static Hemmed,
        ),
    ),
    (
        With<MoveStep>,
        Without<Dead>,
        Without<ForcedMove>,
        Allow<Unpredicted>,
    ),
>;

/// The living walkers steering steers, and the friends that step aside among them.
type Steerers<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        (
            &'static StableId,
            &'static Position,
            (Option<&'static Team>, Option<&'static UnitType>),
            Has<Altitude>,
            (Option<&'static StatusTags>, Option<&'static FlightGoal>),
        ),
        &'static mut Destination,
        (
            &'static MoveStep,
            Option<&'static ZeroHourDrive>,
            &'static BrakedStep,
            Option<&'static Facing>,
        ),
        (&'static Body, Has<Trampler>, Option<&'static Footing>),
        RouteMut,
        (
            &'static mut Progress,
            &'static mut ArrivedAt,
            &'static Leaving,
            &'static mut AsideDepth,
            &'static mut Hemmed,
        ),
        Option<&'static UnitTags>,
        Has<ForcedMove>,
    ),
    Without<Dead>,
>;

/// The walkers' steering: the crowd's costs counted, then each walker steered round the units in
/// its way.
#[derive(Debug)]
pub(crate) struct Steerings;

impl Steerings {
    /// Counts the units that stand this tick in the crowd's costs, of any team or none, before the
    /// routes are planned: each hemmed in as such, each other that is not firm and that the mode's
    /// `CrowdBook` lets a walker of its team move as one its team's walkers may move, and every
    /// other as one they may not (04-capabilities/navigation.md, A route prices the units on it;
    /// 04-capabilities/navigation.md, A friend that cannot yield is firm, and a stuck walker's
    /// route walls it). A unit of a layer whose bodies pass through each other is in no walker's
    /// way, and counts in none (04-capabilities/navigation.md, Fliers share a layer).
    pub(super) fn price_crowds(
        bodies: SteerBodies<'_, '_>,
        (crowd, tick, rate): (Res<'_, CrowdBook>, Res<'_, SimTick>, Res<'_, MatchRate>),
        (grid, costs): (Option<Res<'_, PathingGrid>>, Option<ResMut<'_, CrowdCosts>>),
    ) {
        let Some(mut costs) = costs else {
            return;
        };
        let now = tick.start();
        let standing = bodies.iter().filter_map(
            |((&id, &at, body, team, _), destination, tags, (progress, at_work, _, hemmed))| {
                if Walking::walks(destination, tags, Motion::Own)
                    || crowd.layer_passes(body.layer())
                {
                    return None;
                }
                let team = team.copied();
                let hemmed = hemmed.holds(now, *rate);
                let standing = if hemmed {
                    Standing::Hemmed
                } else if !Walking::firm(progress, at_work, tags, hemmed)
                    && crowd.moves.may_move(team, team)
                {
                    Standing::Movable
                } else {
                    Standing::Held
                };
                Some(Stamp {
                    body: IndexedBody {
                        layers: PathingGrid::body_layers(grid.as_deref(), body, at.get()),
                        ..IndexedBody::of(id, at.get(), body)
                    },
                    team,
                    standing,
                })
            },
        );
        costs.update(standing);
    }

    /// Steers each walker round the units in their way, as `Steering::steer` says, in stable-id
    /// order, with the work the planner has left this tick; once it has none, the rest keep their
    /// routes, and steer again in a later tick. A walker is stuck once it has come no half a step,
    /// a mover half its speed, nearer its waypoint than ever for the ticks of
    /// `Progress::stuck_after`, and only coming so near starts its count again, not a detour. A
    /// predicting client counts the units it holds that stand: one that stands has not moved since
    /// the server sent it. With no pathing grid no walker steers, and one that does not walk this
    /// tick, waits for its route, or has none ahead, does not either: none of them takes a place in
    /// the order. On a server, each unit that stands idle on the next stretch of a walker's way, as
    /// far as its window reaches, and that the mode's `CrowdBook` lets it move, steps aside, as
    /// `Steering::asides` says, to the place `RoutePlanner::yield_place` finds clear of the
    /// walker's passage, which `Steering::passage` reads; one that finds none is hemmed in. A
    /// walker stuck for `Progress::ask_after` asks its route again, and stops past
    /// `Progress::MOST_STUCK_ASKS` such asks; one stuck by its route's last waypoint where a unit
    /// that stands crowds it, as `Steering::crowded` says, passes it, and arrives. A walker that
    /// touches the crowd that arrived at its goal arrives, as `Steering::packed` says; one that
    /// leaves its producer takes no short route round its team's units.
    pub(super) fn steer<F: RoleForm>(
        (rate, index, tick): (Res<'_, MatchRate>, Res<'_, EntityIndex>, Res<'_, SimTick>),
        mut asks: ResMut<'_, DueIndex<Route>>,
        If((grid, mut planner, mut budget)): If<(
            Res<'_, PathingGrid>,
            ResMut<'_, RoutePlanner>,
            ResMut<'_, RouteBudget>,
        )>,
        (statics, crowd, (navigation, models), mut stalled): (
            Res<'_, BodyIndex>,
            Res<'_, CrowdBook>,
            (
                Res<'_, ById<UnitType, UnitNavigationData>>,
                Res<'_, ById<UnitType, MovementModel>>,
            ),
            ResMut<'_, StalledWalkers>,
        ),
        mut units: ParamSet<'_, '_, (SteerBodies<'_, '_>, Steerers<'_, '_>)>,
        (mut steering, mut order, mut asides, mut passages, (mut near, mut crossed, mut places)): (
            Local<'_, Steering>,
            Local<'_, Ordered>,
            Local<'_, Vec<Aside>>,
            Local<'_, Vec<Vec3>>,
            (
                Local<'_, Vec<IndexedBody>>,
                Local<'_, Vec<IndexedBody>>,
                Local<'_, Vec<IndexedBody>>,
            ),
        ),
        (crushers, relations): (
            Res<'_, ById<UnitType, CrushSpec>>,
            OnMatch<'_, '_, Relations>,
        ),
    ) {
        let now = tick.start();
        let relations = relations.get();
        let hemmed_now = |hemmed: &Hemmed| hemmed.holds(now, *rate);
        let bodies = units.p0();
        let read = bodies.iter().map(
            |(
                (&id, &at, body, team, unit_type),
                destination,
                tags,
                (progress, at_work, arrived, hemmed),
            )| {
                TickBody {
                    body: IndexedBody {
                        layers: PathingGrid::body_layers(Some(&grid), body, at.get()),
                        ..IndexedBody::of(id, at.get(), body)
                    },
                    team: team.copied(),
                    gait: UnitNavigationData::gait_of(&navigation, unit_type),
                    walks: Walking::walks(destination, tags, Motion::Own),
                    passes: crowd.passes(body.layer(), tags),
                    idle: destination.is_some_and(|destination| destination.get().is_none())
                        && !Walking::firm(progress, at_work, tags, hemmed_now(hemmed)),
                    arrived: arrived.get(),
                    tags: tags.map_or(TagSet::NONE, |tags| tags.tags),
                }
            },
        );
        steering.read(crowd.moves, read);
        let mut walkers = units.p1();
        // The places the friends that step aside walk to unbraked, which no other takes, as one
        // braked behind a unit holds none it does not reach (04-capabilities/navigation.md,
        // Friends step aside to places apart); a predicting client takes its steps aside from the
        // server.
        if !F::PREDICTS {
            let places = walkers.iter().filter_map(
                |(
                    _,
                    (&id, _, (team, _), ..),
                    destination,
                    (_, _, braked, _),
                    (body, tramples, footing),
                    _,
                    (.., depth, _),
                    ..,
                )| {
                    let place = destination
                        .get()
                        .filter(|_| depth.steps_aside() && braked.get().is_none())?;
                    // A place keeps the layer its route ends on, across the decks or not.
                    let layer =
                        grid.layer_at(Walker::walking(Some(body), tramples, footing), place);
                    Some(AsidePlace {
                        body: IndexedBody {
                            layers: layer.into(),
                            ..IndexedBody::of(id, place, body)
                        },
                        team: *team?,
                    })
                },
            );
            steering.read_asides(places);
        }
        let stuck_ticks = Progress::stuck_after(*rate);
        let ask_ticks = Progress::ask_after(*rate);
        let ordered = walkers
            .iter()
            .filter(
                |(_, (.., (status, goal)), destination, _, _, route, _, tags, forced)| {
                    !Walking::held(*status, *goal)
                        && Walking::walks(Some(destination), *tags, Motion::of(*forced))
                        && route.asked().is_none()
                        && !route.read().ahead().is_empty()
                },
            )
            .map(|(entity, (&id, ..), ..)| Keyed { id, entity });
        asides.clear();
        passages.clear();
        let mut stalls = 0;
        for &Keyed { entity, .. } in order.sort(ordered) {
            let (
                _,
                (&id, &at, (team, unit_type), flies, _),
                mut destination,
                (step, drive, last, facing),
                (body, tramples, footing),
                mut route,
                progress,
                tags,
                _,
            ) = walkers.get_mut(entity).expect("a walker in the order");
            let (mut progress, mut arrived, leaving, mut walk, _) = progress;
            let depth = *walk;
            let goal = route.goal().expect("a walker with a way ahead has a goal");
            // A mover comes nearer by its speed, which it gains and loses over ticks, not by its
            // step (04-capabilities/navigation.md, A mover keeps a velocity); a walker braked
            // behind a unit that moves by the step the brake let it take, and one braked to a stop,
            // a mover among them, by its whole step, so it is stuck (04-capabilities/navigation.md,
            // A walker brakes behind a unit that blocks it).
            let full = step.get();
            let braked = last.get();
            let stepped = braked
                .filter(|&braked| braked > Num::ZERO)
                .map_or(full, |braked| braked.min(full));
            let pace = match drive {
                Some(drive) if braked != Some(Num::ZERO) => drive.speed(),
                _ => stepped,
            };
            let stuck_for = progress.track(at.get(), route.read().ahead()[0], pace);
            // A flier steers in the plane of its route, as it walks (04-capabilities/navigation.md,
            // A flier walks in the plane).
            let position = at.get();
            let position = if flies {
                Vec3::new(position.x, goal.y, position.z)
            } else {
                position
            };
            let model = unit_type.map_or(MovementModel::Step, |&unit_type| {
                MovementModel::of(&models, unit_type)
            });
            let ahead = route.read().ahead();
            let going = facing.and_then(|&facing| Walking::going(&model, position, facing, ahead));
            let steered = Steered {
                id,
                position,
                way: going.map(|going| going.way),
                team: team.copied(),
                gait: UnitNavigationData::gait_of(&navigation, unit_type),
                through: route.read().is_through(),
                step: step.get(),
                walker: Walker::walking(Some(body), tramples, footing),
                layers: PathingGrid::body_layers(Some(&grid), body, at.get()),
                stuck: stuck_for >= stuck_ticks,
                passing: crowd.passes(body.layer(), tags),
                goal,
                ignores: destination.unit().or_else(|| leaving.container()),
                depth,
                crush: unit_type
                    .and_then(|&unit_type| crushers.get(unit_type))
                    .map(|crush| crush.crushes),
                on_layer: route.read().on_layer(),
            };
            if steering.packed(&steered) {
                Destination::route_to(&mut destination, None);
                ArrivedAt::set(&mut arrived, Some(goal));
                AsideDepth::set(&mut walk, AsideDepth::default());
                route.clear();
                progress.restart();
                continue;
            }
            // One stuck by the last waypoint of its route where a unit that stands crowds it is as
            // near as it gets: it passes it, and the move arrives (04-capabilities/navigation.md, A
            // walker stuck by a crowded goal has arrived).
            if let ([last], true) = (route.read().ahead(), steered.stuck)
                && steering.crowded(&steered, *last)
            {
                route.advance();
                progress.restart();
                continue;
            }
            if !F::PREDICTS {
                let start = passages.len();
                Steering::passage(&grid, &steered, route.read().ahead(), &mut passages);
                let number = |at: usize| u32::try_from(at).expect("a tick's passages fit a u32");
                let passage = number(start)..number(passages.len());
                let before = asides.len();
                let stretch = (route.read().ahead()[0], Steering::reach(&grid));
                steering.asides(&steered, stretch, &passage, &mut asides);
                if asides.len() == before {
                    passages.truncate(start);
                }
                // A stuck walker moves the friend that stands that brakes it, off its way along its
                // facing, as a mover turning on its arc meets one off its route, as Zero Hour's
                // `processCollision` has a soldier that blocks a moving vehicle move away
                // (04-capabilities/navigation.md, A stuck walker moves the friend that brakes it).
                if let (true, Some(by), Some(&facing)) = (steered.stuck, last.by(), facing) {
                    let reach = Steering::reach(&grid);
                    let [x, z] = facing.way();
                    let ahead = steered.position + Vec3::new(x * reach, Num::ZERO, z * reach);
                    let start = passages.len();
                    passages.extend([steered.position, ahead]);
                    let passage = number(start)..number(passages.len());
                    let before = asides.len();
                    steering.asides(&steered, (ahead, reach), &passage, &mut asides);
                    if let Some(at) = asides[before..].iter().position(|aside| aside.id == by) {
                        asides.swap(before, before + at);
                        asides.truncate(before + 1);
                    } else {
                        asides.truncate(before);
                        passages.truncate(start);
                    }
                }
            }
            // A walker that leaves its producer passes through its team's units, so it steers
            // round none of them (04-capabilities/navigation.md, A new unit leaves its exit).
            let leaves = leaving.walks_out();
            if let Some(detour) = (!leaves)
                .then(|| {
                    steering.steer(
                        (&mut planner, &mut budget),
                        (&grid, &statics, &relations),
                        &steered,
                        route.read().ahead(),
                    )
                })
                .flatten()
            {
                route.splice(at.get(), steering.short(), detour.skipped, detour.reached);
            }
            // A detour frees a walker only as it walks it, so one that stays stuck asks its route
            // again, detour or none (04-capabilities/navigation.md, A walker progresses only when
            // it comes nearer its waypoint).
            if stuck_for >= ask_ticks {
                let dues = &mut UnitDues::new(&mut asks, id, entity);
                route.ask_stuck(&mut progress, tick.start(), dues);
                stalls += 1;
            }
        }
        stalled.set(stalls);
        // Each friend steps aside once a tick, for the first walker by stable id that moves it;
        // a predicting client moves none, as stepping aside is the server's.
        asides.sort_unstable_by_key(|aside| (aside.id, aside.by));
        asides.dedup_by_key(|aside| aside.id);
        let mut stepped = false;
        for aside in &*asides {
            // A step aside floods its window for a place, so the steps stop at the tick's limit
            // as the routes do, and the friends left step aside in a later tick; but the tick's
            // first, as the routes of a walker its friends hem in spend the limit before them
            // each tick, and they would never step aside.
            if stepped && budget.is_spent() {
                break;
            }
            stepped = true;
            let Some(entity) = index.get(aside.id) else {
                continue;
            };
            let (
                _,
                (&id, position, (team, unit_type), ..),
                mut destination,
                _,
                (body, tramples, footing),
                mut route,
                (mut progress, .., mut walk, mut hemmed),
                ..,
            ) = walkers
                .get_mut(entity)
                .expect("a friend that stands is a walker");
            let passage = Passage {
                points: &passages[aside.passage.start as usize..aside.passage.end as usize],
                radius: aside.radius,
            };
            let friend = IndexedBody::of(id, position.get(), body);
            let ours = *team.expect("a friend that steps aside is of a team");
            // One that its stretch put on the way, but that the walker's route ahead passes, stays.
            if passage.clears(friend) {
                continue;
            }
            let walker = Walker::walking(Some(body), tramples, footing);
            let clearance = grid.clearance(walker);
            let twin = grid.twin(walker);
            let cells = clearance.grid();
            let window = Window::around(
                cells,
                cells.nearest_cell(position.get()),
                Steering::YIELD_WINDOW,
            );
            // It ends on no place another friend steps aside to (04-capabilities/navigation.md,
            // Friends step aside to places apart).
            let layers = (friend, twin.map(|twin| twin.layer()));
            steering.asides_near(&grid, layers, ours, aside.by, &mut places);
            // A friend that steps ahead of the walker keeps the walker's depth, so a column chains
            // as far as it reaches; one that steps aside goes a step deeper. Its search passes
            // through the idle friends it may move, and again past them as blockers when its place
            // to a side takes it too deep to move them (04-capabilities/navigation.md, A friend
            // yields through the friends that yield). With no place through them, it searches
            // again across the friends it does not pass through (04-capabilities/navigation.md, A
            // friend yields across the friends it may not move).
            let mut place = |friends, unmoved| {
                let standing = (&mut *near, &mut *crossed);
                steering.standing_near(&grid, (friend, ours), (friends, unmoved), standing);
                // With no friend to cross, the search would be the walled one again.
                if unmoved == Unmoved::Cross && crossed.is_empty() {
                    return None;
                }
                let short = Short {
                    window,
                    blockers: &near,
                    crossed: &crossed,
                };
                let walkable = Walkable {
                    short: Some(short),
                    ..Walkable::of(clearance, &statics).across(twin)
                };
                budget.take(planner.yield_place(walkable, friend, aside.to, passage, &places))
            };
            debug_assert!(aside.depth.clears(), "a walk too deep moves no friend");
            let from = position.get();
            let side = aside.depth.deeper(from, aside.by);
            let pass = Friends::Pass(MovedBy {
                team: team.copied(),
                gait: UnitNavigationData::gait_of(&navigation, unit_type),
                blocked: false,
            });
            let mut found = None;
            for unmoved in [Unmoved::Wall, Unmoved::Cross] {
                found = place(pass, unmoved);
                if !side.clears() && found.is_some_and(|to| !passage.leads_to(to.position)) {
                    found = place(Friends::Block, unmoved);
                }
                if found.is_some() {
                    break;
                }
            }
            // One with no place clear of the walker's way stays, firm, and the walker's routes
            // go round it (04-capabilities/navigation.md, A friend that cannot yield is firm,
            // and a stuck walker's route walls it).
            let Some(placed) = found else {
                Hemmed::mark(&mut hemmed, now);
                continue;
            };
            let to = placed.position;
            // It asks its route as it takes its destination, as the routing does, so the moves
            // of this tick do not drop the destination of a walker with no route yet.
            Destination::route_to(&mut destination, Some(to));
            steering.take(AsidePlace {
                body: placed,
                team: ours,
            });
            let depth = if passage.leads_to(to) {
                aside.depth.ahead(from, aside.by)
            } else {
                side
            };
            AsideDepth::set(&mut walk, depth);
            let ask = RouteAsk {
                goal: WalkGoal::Point(to),
                tick: tick.start(),
                party: None,
            };
            route.ask(
                ask,
                &mut progress,
                &mut UnitDues::new(&mut asks, id, entity),
            );
        }
    }
}
