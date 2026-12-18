use campfire_common::PlayerSlot;

use super::*;

/// Over 1 m cells from (0, 0) to (20, 12), a wall from (4, 0) to (6, 4), as in
/// `a_walker_goes_round_a_wall_smoothed_past_its_corners_and_never_through_it`, and `more` walls,
/// for walkers of no body and, on the air layer, of a quarter meter, which no wall blocks. Its
/// 240 cells let a tick's work plan a party of a few.
fn walled(more: &[([i64; 2], [i64; 2])]) -> Match {
    walled_to([20, 12], more)
}

/// The walled scene up to `max`.
fn walled_to(max: [i64; 2], more: &[([i64; 2], [i64; 2])]) -> Match {
    let box_of = |[x0, z0]: [i64; 2], [x1, z1]: [i64; 2]| {
        let area = [[x0, z0], [x1, z0], [x1, z1], [x0, z1]].map(|point| point.map(Num::int));
        Polygon::new(area).unwrap()
    };
    let walls: Vec<Wall> = [([4, 0], [6, 4])]
        .iter()
        .chain(more)
        .map(|&(low, high)| Wall {
            layer: Layer::FIRST,
            surface: None,
            area: box_of(low, high),
        })
        .collect();
    let mut game = walk_match();
    let air = Walker {
        layer: AIR,
        radius: Distance::new(Num::QUARTER).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    };
    Navigation::load_walled(
        &mut game,
        Num::ONE,
        [0, 0],
        max,
        vec![ground(Num::ZERO), air],
        &walls,
    );
    game
}

/// The route of a walker of no body from (2, 1) to (8, 1) round the wall: over its top, row 4,
/// by (3.5, 4.5) and (6.5, 4.5).
fn over_the_wall() -> [Vec3; 3] {
    [halves(7, 9), halves(13, 9), halves(16, 2)]
}

/// The party of an order sent first in tick 0 by player 0, to `goal`.
const fn ordered(goal: Vec3) -> Party {
    Party {
        key: PartyKey::Order {
            tick: Tick::new(0),
            player_slot: PlayerSlot::new(0),
            number: 0,
        },
        goal,
    }
}

/// A walker of no body at `position` that asks in tick 0 for its route to `goal` as one of `party`.
fn member(game: &mut Match, position: Vec3, goal: Vec3, party: Party) -> StableId {
    let id = Navigation::unit(game, position, Some(goal));
    Navigation::ask_route(
        game,
        id,
        RouteAsk {
            goal: WalkGoal::Point(goal),
            tick: Tick::new(0),
            party: Some(party),
        },
    );
    id
}

fn route_searches(game: &Match) -> u64 {
    game.resource::<RoutePlanner>().searches()
}

#[test]
fn a_party_searches_once_and_each_member_takes_the_route_from_the_last_waypoint_it_sees() {
    // A move away from the box of (1, 1), (2, 1) and (3, 1), center (2, 1), to (8, 1): their
    // goals are (7, 1), (8, 1) and (9, 1). The route is searched from (2, 1), the nearest the
    // center, to (8, 1), by the walled scene's route. Each sees its first waypoint, (3.5, 4.5),
    // and not the second or the goal past the wall; from the second, (6.5, 4.5), the straight
    // line to each goal is clear, so each ends on its own.
    let mut game = walled(&[]);
    let party = ordered(Vec3::from((8, 0, 1)));
    let members = [1, 2, 3].map(|x| {
        member(
            &mut game,
            Vec3::from((x, 0, 1)),
            Vec3::from((x + 6, 0, 1)),
            party,
        )
    });
    let before = route_searches(&game);
    game.step();
    assert_eq!(route_searches(&game) - before, 1);
    let [first, second, goal] = over_the_wall();
    for (member, own) in members.into_iter().zip([7, 8, 9]) {
        assert_eq!(
            Navigation::ahead(&game, member),
            [first, second, Vec3::from((own, 0, 1))],
            "{own}"
        );
        let route = game.part::<Route>(member);
        assert!(route.is_reached());
        assert!(route.asked().is_none());
    }

    // A move into the box of (1, 1), (2, 1) and (9, 5), center (5, 3): every goal is (8, 1),
    // and (2, 1) is nearest the center, √13 m off, against √20 m. The unit at
    // (9, 5) sees the goal itself past the wall's corner, so its route is the goal alone.
    let mut game = walled(&[]);
    let party = ordered(goal);
    let ids = [
        Vec3::from((1, 0, 1)),
        Vec3::from((2, 0, 1)),
        Vec3::from((9, 0, 5)),
    ]
    .map(|at| member(&mut game, at, goal, party));
    game.step();
    assert_eq!(route_searches(&game), 1);
    let routes = ids.map(|id| Navigation::ahead(&game, id).to_vec());
    assert_eq!(
        routes,
        [
            over_the_wall().to_vec(),
            over_the_wall().to_vec(),
            vec![goal]
        ]
    );
}

#[test]
fn a_member_that_the_shared_route_stops_short_of_its_goal_plans_its_own() {
    // Walls from (4, 0) to (6, 4) and from (4, 5) to (6, 12) leave a gap a meter wide at z from 4
    // to 5, which a walker of no body passes and one of a meter's radius does not. Both, one
    // party, go from x = 1 to (10, 2): the party searches for the wide one, whose route stops
    // short of the gap, so the narrow one plans its own, a second search, and reaches the goal.
    let mut game = walk_match();
    let box_of = |[x0, z0]: [i64; 2], [x1, z1]: [i64; 2]| {
        let area = [[x0, z0], [x1, z0], [x1, z1], [x0, z1]].map(|point| point.map(Num::int));
        Polygon::new(area).unwrap()
    };
    let walls = [([4, 0], [6, 4]), ([4, 5], [6, 12])].map(|(low, high)| Wall {
        layer: Layer::FIRST,
        surface: None,
        area: box_of(low, high),
    });
    Navigation::load_walled(
        &mut game,
        Num::ONE,
        [0, 0],
        [20, 12],
        vec![ground(Num::ZERO), ground(Num::ONE)],
        &walls,
    );
    let goal = Vec3::from((10, 0, 2));
    let party = ordered(goal);
    let narrow = member(&mut game, Vec3::from((1, 0, 2)), goal, party);
    let wide = Navigation::walker_at(&mut game, (1, 0, 8))
        .circle(Num::ONE)
        .walks(Num::ONE, Some(goal))
        .place(&mut game);
    let ask = RouteAsk {
        goal: WalkGoal::Point(goal),
        tick: Tick::new(0),
        party: Some(party),
    };
    Navigation::ask_route(&mut game, wide, ask);
    game.step();
    assert_eq!(route_searches(&game), 2);
    assert!(game.part::<Route>(narrow).is_reached());
    assert!(!game.part::<Route>(wide).is_reached());
}

#[test]
fn a_member_whose_ask_waited_from_an_earlier_tick_plans_with_its_party() {
    // One walker asked alone in tick 0 for (9, 5), and waits; in tick 3 it joins a party with
    // another, and keeps its first tick. The two still search once.
    let mut game = walled(&[]);
    let goal = Vec3::from((8, 0, 1));
    let early = Navigation::unit(&mut game, (2, 0, 1), Some(Vec3::from((9, 0, 5))));
    Navigation::ask_route(
        &mut game,
        early,
        RouteAsk {
            goal: WalkGoal::Point(Vec3::from((9, 0, 5))),
            tick: Tick::new(0),
            party: None,
        },
    );
    *game.part_mut::<Destination>(early) = Destination::to(Some(goal));
    let party = ordered(goal);
    Navigation::ask_route(
        &mut game,
        early,
        RouteAsk {
            goal: WalkGoal::Point(goal),
            tick: Tick::new(3),
            party: Some(party),
        },
    );
    assert_eq!(game.part::<Route>(early).asked(), Some(Tick::new(0)));
    let late = Navigation::unit(&mut game, (3, 0, 1), Some(goal));
    Navigation::ask_route(
        &mut game,
        late,
        RouteAsk {
            goal: WalkGoal::Point(goal),
            tick: Tick::new(3),
            party: Some(party),
        },
    );
    game.step();
    assert_eq!(route_searches(&game), 1);
    for id in [early, late] {
        assert_eq!(Navigation::ahead(&game, id), over_the_wall());
    }
}

#[test]
fn a_member_that_sees_no_waypoint_plans_its_own_route() {
    // A second wall from (2, 4) to (3, 6) hides (1, 5) from the shared route's waypoints:
    // the line to each crosses column 2 in row 4. Of the box of (2, 1) and (1, 5), center
    // (1.5, 3), the member at (2, 1), the lower id of the two as near, plans for both, and
    // the member at (1, 5) searches its own route to its goal, (7.5, 3). The first's goal,
    // (8.5, −1), is taken into the bounds, (8.5, 0), which it sees from (6.5, 4.5).
    let mut game = walled(&[([2, 4], [3, 6])]);
    let party = ordered(Vec3::from((8, 0, 1)));
    let near = member(&mut game, Vec3::from((2, 0, 1)), halves(17, 0), party);
    let hidden = member(&mut game, Vec3::from((1, 0, 5)), halves(15, 6), party);
    game.step();
    assert_eq!(route_searches(&game), 2);
    let [first, second, _] = over_the_wall();
    assert_eq!(
        Navigation::ahead(&game, near),
        [first, second, halves(17, 0)]
    );
    let own = Navigation::ahead(&game, hidden);
    assert_eq!(own.last(), Some(&halves(15, 6)));
    assert!(game.part::<Route>(hidden).is_reached());
    assert!(!own.contains(&first));
}

#[test]
fn a_party_plans_once_for_each_layer_it_moves_on() {
    // Two walkers of no body on the ground at (2, 1) and (3, 1), two of a quarter meter in the
    // air at (2, 1) and (2, 2); no wall blocks the air, so the air's route is the goal it sees,
    // with no search (04-capabilities/navigation.md, A route in sight is a line). The ground's is
    // searched from (2, 1), the lower id of the two as near the center, (2.5, 1.5): one search.
    let mut game = walled(&[]);
    let goal = Vec3::from((8, 0, 1));
    let party = ordered(goal);
    let ground = [2, 3].map(|x| member(&mut game, Vec3::from((x, 0, 1)), goal, party));
    let body = BodyForm::new(BodyShape::circle(Num::QUARTER).unwrap(), AIR);
    let air = [1, 2].map(|z| {
        let id = Navigation::walker_at(&mut game, (2, 0, z))
            .body(body)
            .walks(Num::ONE, Some(goal))
            .place(&mut game);
        Navigation::ask_route(
            &mut game,
            id,
            RouteAsk {
                goal: WalkGoal::Point(goal),
                tick: Tick::new(0),
                party: Some(party),
            },
        );
        id
    });
    game.step();
    assert_eq!(route_searches(&game), 1);
    for id in ground {
        assert_eq!(Navigation::ahead(&game, id), over_the_wall());
    }
    for id in air {
        assert_eq!(Navigation::ahead(&game, id), [goal]);
    }
}

#[test]
fn a_party_whose_tests_pass_the_ticks_limit_finishes_in_the_next_tick() {
    // Twelve walkers of no body at (2.5, 3.5), all to (8.5, 3.5), over 1 m cells from (0, 0) to
    // (10, 6), whose 60 cells limit a tick's work, and a post on cell (5, 3), on the line between.
    // A line test with no wall costs 1, and what it searches of the static index: the post, its
    // one body, passed over in place of its rows, 1, and tested where it lies within the line's
    // columns, 1 more. The search costs 15 but for the index: the test that the goal is clear,
    // the line to it, which the post blocks, the 8 cells it expands, and the smoothing's 5 tests;
    // and 12 of the index: the goal's test 1, the line's 2, and the smoothing's 2, 2, 2, 2 and,
    // for the leg past the post, 1: 27. Its route goes round the post by one waypoint, and each
    // member tests two lines, each at 1 and the index's 2: 6. Before member m, the work is
    // 27 + 6m, which meets the limit at m = 6. So members 0 to 5 take their routes, and 6 to 11
    // wait for the next tick, which searches once more, for their own party.
    let mut game = walk_match();
    Navigation::load_open_pathing(
        &mut game,
        Num::ONE,
        [0, 0],
        [10, 6],
        vec![ground(Num::ZERO)],
    );
    let post = BodyForm::new(
        BodyShape::box_sized([Num::ONE, Num::ONE]).unwrap(),
        Layer::FIRST,
    );
    Navigation::walker_at(&mut game, halves(11, 7))
        .body(post)
        .place(&mut game);
    let goal = halves(17, 7);
    let party = ordered(goal);
    let members: Vec<StableId> = (0..12)
        .map(|_| member(&mut game, halves(5, 7), goal, party))
        .collect();
    let waiting = |game: &Match| -> Vec<usize> {
        (0..members.len())
            .filter(|&at| game.part::<Route>(members[at]).asked().is_some())
            .collect()
    };
    game.step();
    assert_eq!(waiting(&game), (6..12).collect::<Vec<_>>());
    assert_eq!(route_searches(&game), 1);
    game.step();
    assert!(waiting(&game).is_empty());
    assert_eq!(route_searches(&game), 2);
    assert!(
        members
            .iter()
            .all(|&id| game.part::<Route>(id).is_reached())
    );
}

#[test]
fn a_spawn_group_on_its_path_shares_a_route_and_a_unit_off_it_plans_its_own() {
    // Three walkers at (2, 1) on their path from there to (8, 1), bound for (8, 1). As one spawn
    // group they search once; each of a group of its own, three times; one of the group that left
    // its path, by itself.
    let lane = [Vec3::from((2, 0, 1)), Vec3::from((8, 0, 1))];
    for (groups, left, searches) in [
        ([0, 0, 0], false, 1),
        ([0, 1, 2], false, 3),
        ([0, 0, 0], true, 2),
    ] {
        let mut game = walled(&[]);
        Navigation::load_paths(&mut game, Paths::new([("lane", &lane[..])]));
        let ids: Vec<StableId> = (0..3)
            .map(|_| Navigation::unit(&mut game, (2, 0, 1), Some(Vec3::from((8, 0, 1)))))
            .collect();
        for (at, &id) in ids.iter().enumerate() {
            let mut walker = PathWalker::start(PathEnd::Start, ids[groups[at]]);
            if left && at == 2 {
                walker.leave();
            }
            game.insert_parts(id, (walker, OnPath::new(PathId::new(0))));
        }
        game.step();
        assert_eq!(route_searches(&game), searches, "{groups:?} {left}");
        for id in ids {
            assert_eq!(Navigation::ahead(&game, id), over_the_wall());
        }
    }
}
