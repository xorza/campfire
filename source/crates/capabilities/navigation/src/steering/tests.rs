use campfire_geometry::{Bounds, Grid, Radius, Shape};
use campfire_names::TagNames;
use campfire_sim::IdAllocator;
use campfire_units::Surfaces;

use super::*;
use crate::route::internals::PlannedRoute;
use crate::terrain::WallGrid;
use crate::walker_kinds::WalkerKinds;

/// The point `(x, z)` in eighths of a meter.
fn eighths(x: i64, z: i64) -> Vec3 {
    let eighth = |value: i64| Num::from_bits(value << (Num::FRAC_BITS - 3));
    Vec3::new(eighth(x), Num::ZERO, eighth(z))
}

#[test]
fn a_wide_walker_counts_every_unit_that_blocks_a_cell_of_its_window() {
    // Cells of 0.25 m, so a window reaches 8 cells, 2 m, each way. A walker of 2.5 m at
    // (0.875, 0), the center of its cell, bound for (8, 0), looks 2 m ahead, to (2.875, 0);
    // a unit of 0.25 m that stands at (5.375, 0) comes 2.5 m from there, within the two
    // radii, 2.75 m, so the walker steers, and the unit blocks the window's last centers. It
    // is a blocker, which a search of twice the window, to x = 4.875, would miss: the index's
    // buckets are 5 m, twice the walker, and the unit's box, from x = 5.125, is in the second.
    let quarter = Num::QUARTER;
    let wide = Num::from_int(10).unwrap() * quarter;
    let walker = Walker {
        layer: Layer::FIRST,
        radius: Distance::new(wide).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    };
    let bounds = Bounds::new(
        [Num::from_int(-8).unwrap(); 2],
        [Num::from_int(8).unwrap(); 2],
    );
    let cells = Grid::new(quarter, bounds.unwrap()).unwrap();
    let mut planner = RoutePlanner::new(&cells, 1);
    let mut budget = RouteBudget::new(planner.limit());
    let grid = PathingGrid::new(cells, WalkerKinds::from([walker]), &WallGrid::default());
    let statics = BodyIndex::default();
    let mut ids = IdAllocator::default();
    let (id, blocker) = (ids.allocate(), ids.allocate());
    let standing = IndexedBody {
        id: blocker,
        position: eighths(43, 0),
        shape: Shape::Circle(Radius::new(quarter).unwrap()),
        layers: Layer::FIRST.into(),
        opening: BodyOpening::NONE,
    };
    let mut steering = Steering::default();
    let still = TickBody {
        body: standing,
        team: None,
        gait: Gait::Step,
        walks: false,
        passes: false,
        idle: true,
        arrived: None,
        tags: TagSet::NONE,
    };
    steering.read(Moves::Team, [still]);
    let goal = eighths(64, 0);
    let route = PlannedRoute::new(goal, eighths(7, 0), &[goal]);
    let steered = Steered {
        id,
        position: eighths(7, 0),
        way: None,
        team: None,
        gait: Gait::Step,
        through: false,
        step: quarter,
        walker,
        layers: walker.layer.into(),
        stuck: false,
        passing: false,
        goal,
        ignores: None,
        depth: AsideDepth::default(),
        crush: None,
        on_layer: usize::MAX,
    };
    steering.steer(
        (&mut planner, &mut budget),
        (&grid, &statics, &Relations::default()),
        &steered,
        route.read().ahead(),
    );
    assert_eq!(steering.blockers, [standing]);
    // A crusher whose crush selects the enemies finds its way clear through an enemy that
    // stands, so it keeps its route, and steers round one of its team, which is busy, so the
    // crusher may not move it aside.
    let enemies = Filter::parse("enemies", &TagNames::default()).unwrap();
    let crusher = Steered {
        team: Some(Team::new(0)),
        crush: Some(enemies),
        on_layer: usize::MAX,
        ..steered
    };
    for (team, blocked) in [(1, false), (0, true)] {
        let still = TickBody {
            team: Some(Team::new(team)),
            idle: false,
            ..still
        };
        steering.read(Moves::Team, [still]);
        steering.blockers.clear();
        steering.steer(
            (&mut planner, &mut budget),
            (&grid, &statics, &Relations::default()),
            &crusher,
            route.read().ahead(),
        );
        let blockers = if blocked { vec![standing] } else { vec![] };
        assert_eq!(steering.blockers, blockers, "team {team}");
    }
}

#[test]
fn a_stuck_walker_waits_for_a_walker_ahead_but_not_for_the_one_it_steps_aside_for() {
    // One row of quarter-meter cells from x = 0 to 4. A stuck walker of no body at (1.125, 0.125)
    // bound for (2.625, 0.125), its last waypoint, within its window, going +x; a walker of a
    // quarter meter at (1.5, 0.125), 0.375 m ahead, within its body and the stuck walker's step,
    // in the cone of its way, keeps it back and blocks the cells at 1.375 and 1.625, so the short
    // route ends in the stuck walker's own cell, short. It keeps its route and waits; as a step
    // aside for that walker it does not wait, and ends short there; a unit that stands there in
    // place of the walker it does not wait for either; and the walker behind it, at
    // (0.75, 0.125), keeps it back from nothing, so its short route reaches the goal
    // (04-capabilities/navigation.md, A stuck walker waits for the walkers that keep it back).
    let quarter = Num::QUARTER;
    let walker = Walker {
        layer: Layer::FIRST,
        radius: Distance::new(Num::ZERO).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    };
    let bounds = Bounds::new([Num::ZERO; 2], [Num::int(4), quarter]).unwrap();
    let cells = Grid::new(quarter, bounds).unwrap();
    let mut planner = RoutePlanner::new(&cells, 1);
    let grid = PathingGrid::new(cells, WalkerKinds::from([walker]), &WallGrid::default());
    let statics = BodyIndex::default();
    let mut ids = IdAllocator::default();
    let (id, other) = (ids.allocate(), ids.allocate());
    let goal = eighths(21, 1);
    let route = PlannedRoute::new(goal, eighths(9, 1), &[goal]);
    let ahead = |x: i64, walks: bool| TickBody {
        body: IndexedBody {
            id: other,
            position: eighths(x, 1),
            shape: Shape::Circle(Radius::new(quarter).unwrap()),
            layers: Layer::FIRST.into(),
            opening: BodyOpening::NONE,
        },
        team: None,
        gait: Gait::Step,
        walks,
        passes: false,
        idle: false,
        arrived: None,
        tags: TagSet::NONE,
    };
    let stuck = Steered {
        id,
        position: eighths(9, 1),
        way: Direction::of([1, 0]),
        team: None,
        gait: Gait::Step,
        through: false,
        step: quarter,
        walker,
        layers: walker.layer.into(),
        stuck: true,
        passing: false,
        goal,
        ignores: None,
        depth: AsideDepth::default(),
        crush: None,
        on_layer: usize::MAX,
    };
    let aside = Steered {
        depth: AsideDepth::default().deeper(eighths(9, 1), other),
        ..stuck
    };
    let mut steering = Steering::default();
    let mut steer = |body: TickBody, steered: &Steered| {
        steering.read(Moves::Team, [body]);
        let mut budget = RouteBudget::new(planner.limit());
        let detour = steering.steer(
            (&mut planner, &mut budget),
            (&grid, &statics, &Relations::default()),
            steered,
            route.read().ahead(),
        );
        let ids: Vec<StableId> = steering.blockers.iter().map(|body| body.id).collect();
        (detour, ids, steering.short().to_vec())
    };
    let short = Detour {
        skipped: 1,
        reached: false,
    };
    assert_eq!(
        steer(ahead(12, true), &stuck),
        (None, vec![other], vec![eighths(9, 1)])
    );
    assert_eq!(
        steer(ahead(12, true), &aside),
        (Some(short), vec![other], vec![eighths(9, 1)])
    );
    assert_eq!(
        steer(ahead(12, false), &stuck),
        (Some(short), vec![other], vec![eighths(9, 1)])
    );
    let reached = Detour {
        skipped: 1,
        reached: true,
    };
    assert_eq!(
        steer(ahead(6, true), &stuck),
        (Some(reached), vec![], vec![goal])
    );
}

#[test]
fn a_walker_that_passes_steers_round_no_unit_that_passes() {
    // A unit of a quarter meter stands at (1, 0), in the way of a walker of a quarter meter
    // at the origin bound for (6, 0), which looks 2 m ahead: a walker that passes, past a
    // unit that passes too, sees no blocker and keeps its route; one that does not pass
    // steers round it, by a short route to (2, 0).
    let quarter = Num::QUARTER;
    let walker = Walker {
        layer: Layer::FIRST,
        radius: Distance::new(quarter).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    };
    let bounds = Bounds::new([Num::int(-8); 2], [Num::int(8); 2]);
    let cells = Grid::new(quarter, bounds.unwrap()).unwrap();
    let grid = PathingGrid::new(cells, WalkerKinds::from([walker]), &WallGrid::default());
    let statics = BodyIndex::default();
    let mut ids = IdAllocator::default();
    let (id, blocker) = (ids.allocate(), ids.allocate());
    let standing = IndexedBody {
        id: blocker,
        position: eighths(8, 0),
        shape: Shape::Circle(Radius::new(quarter).unwrap()),
        layers: Layer::FIRST.into(),
        opening: BodyOpening::NONE,
    };
    let goal = eighths(48, 0);
    let route = PlannedRoute::new(goal, eighths(0, 0), &[goal]);
    let detours = [true, false].map(|passing| {
        let mut planner = RoutePlanner::new(&cells, 1);
        let mut budget = RouteBudget::new(planner.limit());
        let mut steering = Steering::default();
        let passing_still = TickBody {
            body: standing,
            team: None,
            gait: Gait::Step,
            walks: false,
            passes: true,
            idle: false,
            arrived: None,
            tags: TagSet::NONE,
        };
        steering.read(Moves::Team, [passing_still]);
        let steered = Steered {
            id,
            position: eighths(0, 0),
            way: None,
            team: None,
            gait: Gait::Step,
            through: false,
            step: quarter,
            walker,
            layers: walker.layer.into(),
            stuck: false,
            passing,
            goal,
            ignores: None,
            depth: AsideDepth::default(),
            crush: None,
            on_layer: usize::MAX,
        };
        steering
            .steer(
                (&mut planner, &mut budget),
                (&grid, &statics, &Relations::default()),
                &steered,
                route.read().ahead(),
            )
            .is_some()
    });
    assert_eq!(detours, [false, true]);
}

#[test]
fn a_walk_that_may_move_an_idle_friend_walks_through_it_and_one_too_deep_goes_round() {
    // A walker of a quarter meter of team 0 at the origin, bound for (2, 0), where an idle friend
    // of a quarter meter stands: a walk of its own and a step aside, each of which moves the friend
    // aside, walk straight to it, with no detour; a step aside as deep as `AsideDepth::MOST`, which
    // moves no friend, steers round it, by a short route that cannot end on it, and so does a walk
    // of its own that steps where the friend drives (04-capabilities/navigation.md, A walker walks
    // through the friends it moves aside; 04-capabilities/navigation.md, A walker that steps moves
    // no unit that drives aside).
    let quarter = Num::QUARTER;
    let walker = Walker {
        layer: Layer::FIRST,
        radius: Distance::new(quarter).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    };
    let bounds = Bounds::new([Num::int(-8); 2], [Num::int(8); 2]);
    let cells = Grid::new(quarter, bounds.unwrap()).unwrap();
    let grid = PathingGrid::new(cells, WalkerKinds::from([walker]), &WallGrid::default());
    let statics = BodyIndex::default();
    let mut ids = IdAllocator::default();
    let (id, friend) = (ids.allocate(), ids.allocate());
    let goal = eighths(16, 0);
    let idle = TickBody {
        body: IndexedBody {
            id: friend,
            position: goal,
            shape: Shape::Circle(Radius::new(quarter).unwrap()),
            layers: Layer::FIRST.into(),
            opening: BodyOpening::NONE,
        },
        team: Some(Team::new(0)),
        gait: Gait::Step,
        walks: false,
        passes: false,
        idle: true,
        arrived: None,
        tags: TagSet::NONE,
    };
    let route = PlannedRoute::new(goal, eighths(0, 0), &[goal]);
    let own = AsideDepth::default();
    let deepest = own.deeper(Vec3::ZERO, id).deeper(Vec3::ZERO, id);
    let driving = TickBody {
        gait: Gait::Drive,
        ..idle
    };
    let cases = [
        (own, idle),
        (own.ahead(Vec3::ZERO, id), idle),
        (deepest, idle),
        (own, driving),
    ];
    let detours = cases.map(|(depth, idle)| {
        let mut planner = RoutePlanner::new(&cells, 1);
        let mut budget = RouteBudget::new(planner.limit());
        let mut steering = Steering::default();
        steering.read(Moves::Team, [idle]);
        let steered = Steered {
            id,
            position: eighths(0, 0),
            way: None,
            team: Some(Team::new(0)),
            gait: Gait::Step,
            through: false,
            step: quarter,
            walker,
            layers: walker.layer.into(),
            stuck: false,
            passing: false,
            goal,
            ignores: None,
            depth,
            crush: None,
            on_layer: usize::MAX,
        };
        steering
            .steer(
                (&mut planner, &mut budget),
                (&grid, &statics, &Relations::default()),
                &steered,
                route.read().ahead(),
            )
            .is_some()
    });
    assert_eq!(detours, [false, false, true, true]);
}

#[test]
fn a_walker_moves_aside_only_an_idle_unit_it_may_move_on_its_next_stretch() {
    // A walker of 0.5 m of team 0 at the origin, bound for (8, 0), with a stretch of 4 m: units of
    // 0.5 m stand round it. An idle friend ahead at (0.875, 0.25), 0.25 m to its left, steps on to
    // the left until it is the two radii, 1 m, off its way, to (0.875, 1); one on the way at
    // (3, 0) steps to its left, to (3, 1). An idle friend behind it at (−0.875, 0), one past the
    // stretch and the two radii at (5, 0), an idle enemy ahead at (0.875, −0.25), and a friend
    // ahead with something under way at (0.25, −0.875) stay; a mode that moves no unit moves none.
    let half = Num::HALF;
    let mut ids = IdAllocator::default();
    let walker = ids.allocate();
    let body = |id, position| IndexedBody {
        id,
        position,
        shape: Shape::Circle(Radius::new(half).unwrap()),
        layers: Layer::FIRST.into(),
        opening: BodyOpening::NONE,
    };
    let mut stands = |position, team, idle| {
        let id = ids.allocate();
        TickBody {
            body: body(id, position),
            team: Some(Team::new(team)),
            gait: Gait::Step,
            walks: false,
            passes: false,
            idle,
            arrived: None,
            tags: TagSet::NONE,
        }
    };
    let bodies = [
        stands(eighths(7, 2), 0, true),
        stands(eighths(24, 0), 0, true),
        stands(eighths(-7, 0), 0, true),
        stands(eighths(40, 0), 0, true),
        stands(eighths(7, -2), 1, true),
        stands(eighths(2, -7), 0, false),
    ];
    let mut steering = Steering::default();
    let steered = Steered {
        id: walker,
        position: eighths(0, 0),
        way: None,
        team: Some(Team::new(0)),
        gait: Gait::Step,
        through: false,
        step: Num::QUARTER,
        walker: Walker {
            layer: Layer::FIRST,
            radius: Distance::new(half).unwrap(),
            tramples: false,
            surfaces: Surfaces::FIRST,
        },
        layers: Layer::FIRST.into(),
        stuck: false,
        passing: false,
        goal: eighths(64, 0),
        ignores: None,
        depth: AsideDepth::default(),
        crush: None,
        on_layer: usize::MAX,
    };
    let stretch = (eighths(64, 0), Num::int(4));
    let mut asides = |moves, depth| {
        steering.read(moves, bodies);
        let mut asides = Vec::new();
        let passage = 3..5;
        steering.asides(
            &Steered { depth, ..steered },
            stretch,
            &passage,
            &mut asides,
        );
        asides.sort_by_key(|aside| aside.id);
        asides
    };
    let aside = |at: usize, to, depth| Aside {
        id: bodies[at].body.id,
        by: steered.id,
        to,
        depth,
        passage: 3..5,
        radius: Distance::new(half).unwrap(),
    };
    // A walk of its own and a step aside 1 deep move them, each aside with the walker's depth,
    // which the friend's own walk keeps ahead of the walker and takes a step deeper to a side;
    // one 2 deep moves none (04-capabilities/navigation.md, An idle friend steps aside;
    // 04-capabilities/navigation.md, A friend yields through the friends that yield).
    let [own, once, twice] = [0, 1, 2].map(|deep| {
        (0..deep).fold(AsideDepth::default(), |depth, _| {
            depth.deeper(Vec3::ZERO, steered.id)
        })
    });
    for walk in [own, once] {
        assert_eq!(
            asides(Moves::Team, walk),
            [
                aside(0, eighths(7, 8), walk),
                aside(1, eighths(24, 8), walk)
            ]
        );
    }
    assert_eq!(asides(Moves::Team, twice), []);
    assert_eq!(asides(Moves::None, own), []);
    // The friend on the way drives: it stays for the walker, which steps, and steps aside for one
    // that drives, or for the walker once its route goes through its team's units or it is stuck
    // (04-capabilities/navigation.md, A walker that steps moves no unit that drives aside).
    let mut driving = bodies;
    driving[1].gait = Gait::Drive;
    steering.read(Moves::Team, driving);
    let mut moved = Vec::new();
    steering.asides(&steered, stretch, &(3..5), &mut moved);
    assert_eq!(moved, [aside(0, eighths(7, 8), own)]);
    moved.clear();
    let drives = Steered {
        gait: Gait::Drive,
        ..steered
    };
    let through = Steered {
        through: true,
        ..steered
    };
    let stuck = Steered {
        stuck: true,
        ..steered
    };
    for walker in [drives, through, stuck] {
        moved.clear();
        steering.asides(&walker, stretch, &(3..5), &mut moved);
        moved.sort_by_key(|aside| aside.id);
        assert_eq!(
            moved,
            [aside(0, eighths(7, 8), own), aside(1, eighths(24, 8), own)]
        );
    }
    // A walk into the friend on the way at (3, 0) passes through it, so it stays, and the friend
    // ahead to the left still steps aside (04-capabilities/navigation.md, A walker passes through
    // the unit it walks into).
    let ignores = Steered {
        ignores: Some(bodies[1].body.id),
        ..steered
    };
    steering.read(Moves::Team, bodies);
    let mut moved = Vec::new();
    steering.asides(&ignores, stretch, &(3..5), &mut moved);
    assert_eq!(moved, [aside(0, eighths(7, 8), own)]);
}

#[test]
fn a_goal_a_standing_unit_crowds_lies_within_the_two_radii_and_the_step_as_the_walker_does() {
    // A unit of 0.5 m stands at the origin; a walker of 0.5 m, a quarter meter a step, stands at
    // (−1.25, 0), the two radii and its step off it, both bounds in. A last waypoint as near is
    // crowded, and one an eighth farther is not; a walker an eighth farther is not crowded either,
    // and none is by the unit its walk goes into (04-capabilities/navigation.md, No personal space
    // between walkers).
    let half = Num::HALF;
    let mut ids = IdAllocator::default();
    let (unit, walker) = (ids.allocate(), ids.allocate());
    let still = TickBody {
        body: IndexedBody {
            id: unit,
            position: Vec3::ZERO,
            shape: Shape::Circle(Radius::new(half).unwrap()),
            layers: Layer::FIRST.into(),
            opening: BodyOpening::NONE,
        },
        team: None,
        gait: Gait::Step,
        walks: false,
        passes: false,
        idle: true,
        arrived: None,
        tags: TagSet::NONE,
    };
    let mut steering = Steering::default();
    steering.read(Moves::Team, [still]);
    let steered = |x: i64| Steered {
        id: walker,
        position: eighths(x, 0),
        way: None,
        team: None,
        gait: Gait::Step,
        through: false,
        step: Num::QUARTER,
        walker: Walker {
            layer: Layer::FIRST,
            radius: Distance::new(half).unwrap(),
            tramples: false,
            surfaces: Surfaces::FIRST,
        },
        layers: Layer::FIRST.into(),
        stuck: true,
        passing: false,
        goal: eighths(10, 0),
        ignores: None,
        depth: AsideDepth::default(),
        crush: None,
        on_layer: usize::MAX,
    };
    assert!(steering.crowded(&steered(-10), eighths(0, 10)));
    assert!(!steering.crowded(&steered(-10), eighths(0, 11)));
    assert!(!steering.crowded(&steered(-11), eighths(0, 10)));
    let ignores = Steered {
        ignores: Some(unit),
        ..steered(-10)
    };
    assert!(!steering.crowded(&ignores, eighths(0, 10)));
}

#[test]
fn a_friend_that_steps_aside_keeps_off_the_places_its_team_steps_aside_to() {
    // Cells of 1 m, so a yield window reaches 16 m each way. A friend of 0.5 m of team 0 at the
    // origin steps aside. Of the places friends of 0.5 m step aside to, those of team 0 at (1, 0)
    // and at (16, 0), its window's edge, hold places it may not end on; one of team 1 at (1, 0)
    // and one of team 0 at (18, 0), past the window, its half cell and the two bounds, do not, nor
    // that of the walker it steps aside for, whose passage it clears instead: the friend steps
    // aside once for the friend of team 0 that steps to (1, 0) and once for another. A place taken
    // this tick by a friend of team 0 at (2, 0) holds one, and one of team 1 none
    // (04-capabilities/navigation.md, Friends step aside to places apart;
    // 04-capabilities/navigation.md, A friend yields across the decks).
    let half = Num::HALF;
    let bounds = Bounds::new([Num::int(-32); 2], [Num::int(32); 2]);
    let cells = Grid::new(Num::ONE, bounds.unwrap()).unwrap();
    let walker = Walker {
        layer: Layer::FIRST,
        radius: Distance::new(half).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    };
    let grid = PathingGrid::new(cells, WalkerKinds::from([walker]), &WallGrid::default());
    let mut ids = IdAllocator::default();
    let mut place = |team: u8, x: i64, layer: u8| AsidePlace {
        body: IndexedBody {
            id: ids.allocate(),
            position: eighths(8 * x, 0),
            shape: Shape::Circle(Radius::new(half).unwrap()),
            layers: Layer::new(layer).into(),
            opening: BodyOpening::NONE,
        },
        team: Team::new(team),
    };
    let friend = place(0, 0, 0).body;
    let places = [
        place(0, 1, 0),
        place(0, 16, 0),
        place(1, 1, 0),
        place(0, 18, 0),
    ];
    let [ours, theirs] = [place(0, 2, 0), place(1, 2, 0)];
    // Places of team 0 on layer 1, which the friend's twin across the decks walks, held only with
    // that twin, and on layer 2, never.
    let [twin, other] = [place(0, 3, 1), place(0, 4, 2)];
    let mut steering = Steering::default();
    steering.read_asides(places.into_iter().chain([twin]));
    steering.take(ours);
    steering.take(theirs);
    steering.take(other);
    let mut held = Vec::new();
    for (by, twin_layer, expected) in [
        (
            places[2].body.id,
            None,
            vec![places[0].body, places[1].body, ours.body],
        ),
        (places[0].body.id, None, vec![places[1].body, ours.body]),
        (
            places[0].body.id,
            Some(Layer::new(1)),
            vec![places[1].body, ours.body, twin.body],
        ),
    ] {
        let layers = (friend, twin_layer);
        steering.asides_near(&grid, layers, Team::new(0), by, &mut held);
        held.sort_by_key(|place| place.id);
        assert_eq!(held, expected);
    }
}
