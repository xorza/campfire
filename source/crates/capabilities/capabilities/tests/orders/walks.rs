//! The walks `orders` gives: to a player's target, along a path and back to it.

use campfire_math::Distance;
use campfire_units::Surfaces;

use super::*;
use crate::ONE;

#[test]
fn a_hero_walks_to_its_players_target() {
    let mut game = orders_match();
    let TwoHeroes { first, second } = TwoHeroes::place(&mut game);
    game.step_with(&[(PlayerSlot::new(0), &move_to(first, 0, 5))]);
    // Straight along z, one meter a tick: exact, and done in the fifth tick.
    assert_eq!(game.part::<Position>(first).get(), Vec3::from((0, 0, 1)));
    assert_eq!(
        game.part::<Destination>(first).get(),
        Some(Vec3::from((0, 0, 5)))
    );
    assert_eq!(game.part::<Position>(second).get(), Vec3::from((4, 2, 0)));
    assert_eq!(game.part::<Destination>(second).get(), None);
    game.run_until(5);
    assert_eq!(game.part::<Position>(first).get(), Vec3::from((0, 0, 5)));
    assert_eq!(game.part::<Destination>(first).get(), None);

    // Offset (3, 0, 4) from slot 1's hero, distance 5: the first meter is 3/5 and 4/5, each
    // rounded once: 10 066 329.6 → 10 066 330 and 13 421 772.8 → 13 421 773. The order keeps
    // the hero's height, y = 2.
    game.step_with(&[(PlayerSlot::new(1), &move_to(second, 7, 4))]);
    assert_eq!(
        game.part::<Position>(second).get(),
        raw(4 * ONE + 10_066_330, 2 * ONE, 13_421_773)
    );
    assert_eq!(
        game.part::<Destination>(second).get(),
        Some(Vec3::from((7, 2, 4)))
    );
}

#[test]
fn a_walker_goes_back_to_its_path_after_a_chase() {
    let waypoints = [
        Vec3::from((0, 0, 0)),
        Vec3::from((4, 0, 0)),
        Vec3::from((4, 0, 4)),
    ];
    let mut game = orders_match_with_paths(Paths::new([("mid", &waypoints[..])]));
    let chaser = armed(
        &mut game,
        combatant(100, 1, 1, 5, 0).on_death(OnDeath::Stay),
        Some(meter()),
    );
    let prey = armed(&mut game, still_target(100), None);
    let walker = (
        OnPath::new(PathId::new(0)),
        PathWalker::start(PathEnd::Start, lone()),
    );
    let chaser = Spawn::of(chaser, (0, 0, 0)).parts(walker).place(&mut game);
    let prey = Spawn::of(prey, (1, 0, 3))
        .team(Team::new(1))
        .place(&mut game);

    // A meter towards the second waypoint, then towards the prey until it is a meter away.
    game.step_with(&[]);
    assert_eq!(game.part::<Position>(chaser).get(), Vec3::from((1, 0, 0)));
    ProgressDues::change_unit(&mut game, chaser, |progress, dues| {
        progress.set_attack_target(Some(AttackTarget::ordered(AttackAim::Enemy(prey))), dues);
    });
    // It walks into the prey, which stands in no way of it (04-capabilities/combat.md, An attack
    // walks into its unit).
    game.step_with(&[]);
    assert_eq!(
        game.part::<Destination>(chaser).goal(),
        Some(WalkGoal::Into {
            unit: prey,
            at: Vec3::from((1, 0, 3))
        })
    );
    game.run_until(4);
    assert_eq!(game.part::<Position>(chaser).get(), Vec3::from((1, 0, 2)));
    assert_eq!(game.part::<Destination>(chaser).get(), None);

    // The prey goes; in tick 4 the chaser drops it, and in tick 5 walks back to the second
    // waypoint, which it never reached, not on to the third.
    let entity = game.unit_entity(prey);
    game.despawn(entity);
    game.run_until(6);
    assert_eq!(
        game.part::<ActionProgress>(chaser)
            .attack_target()
            .and_then(AttackAim::unit),
        None
    );
    assert_eq!(
        game.part::<Destination>(chaser).get(),
        Some(Vec3::from((4, 0, 0)))
    );
}

#[test]
fn a_path_walker_that_arrives_short_of_its_waypoint_waits_there() {
    // A path from (0.5, 1.5) to (6.5, 1.5) on 8 by 3 cells of 1 m, walled off by towers of
    // 0.5 m down column 4, each blocking its own cell: a walker with no body, on the first
    // waypoint as it spawns, walks to the nearest cell it reaches, (3.5, 1.5), 3 m on, in
    // ticks 0 to 2. There it waits, with no destination: it never asks for the route again.
    let half = Num::HALF;
    let place = |x: i64, z: i64| Vec3::new(Num::int(x) + half, Num::ZERO, Num::int(z) + half);
    let waypoints = [place(0, 1), place(6, 1)];
    let mut game = orders_match_with_paths(Paths::new([("mid", &waypoints[..])]));
    let bounds = Bounds::new([Num::int(0), Num::int(0)], [Num::int(8), Num::int(3)]).unwrap();
    let ground = Walker {
        layer: Layer::FIRST,
        radius: Distance::new(Num::ZERO).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    };
    Navigation::load_pathing(&mut game, Grid::new(Num::ONE, bounds).unwrap(), [ground]);
    let tower = Units::load_next_type(&mut game, &UnitTypeCore::default());
    Units::give_type(
        &mut game,
        tower,
        BodyForm::new(BodyShape::circle(half).unwrap(), Layer::FIRST),
    );
    let walker_type = armed(
        &mut game,
        combatant(100, 1, 1, 5, 0).on_death(OnDeath::Stay),
        Some(meter()),
    );
    for z in 0..3 {
        Spawn::of(tower, place(4, z)).place(&mut game);
    }
    let walker = (
        OnPath::new(PathId::new(0)),
        PathWalker::start(PathEnd::Start, lone()),
    );
    let walker = Spawn::of(walker_type, waypoints[0])
        .parts(walker)
        .place(&mut game);
    game.run_until(3);
    assert_eq!(game.part::<Position>(walker).get(), place(3, 1));
    let entity = game.unit_entity(walker);
    let changed = |game: &Match| {
        let unit = game.entity(entity);
        let route = unit.get_ref::<Route>().unwrap().last_changed();
        (route, unit.get_ref::<Destination>().unwrap().last_changed())
    };
    let arrived = changed(&game);
    game.run_until(6);
    assert_eq!(game.part::<Destination>(walker).get(), None);
    assert_eq!(changed(&game), arrived);
}

#[test]
fn a_walker_ordered_to_move_leaves_its_path_until_it_follows_it_again() {
    let waypoints = [
        Vec3::from((0, 0, 0)),
        Vec3::from((4, 0, 0)),
        Vec3::from((4, 0, 4)),
    ];
    let mut game = orders_match_with_paths(Paths::new([("mid", &waypoints[..])]));
    // To the post while away from it, and back to the path once there.
    let mover = r#"
fn on_think(ctx, unit) {
    let post = ctx.find(unit, unit.position, 50, "allies:post")[0];
    if unit.position.is_within(post.position, 0) {
        ctx.order_follow_path();
    } else {
        ctx.order_move(post.position);
    }
}
"#;
    let walker_type = Orders::ai_type(&mut game, &["walker"], &[], Some(mover));
    let post_type = Orders::ai_type(&mut game, &["post"], &[], None);
    Units::give_type(&mut game, walker_type, meter());
    let walker_type = arm(&mut game, walker_type, still_target(10));
    let post_type = arm(&mut game, post_type, standing());
    let led_type = armed(&mut game, still_target(10), Some(meter()));
    let on_path = || {
        (
            OnPath::new(PathId::new(0)),
            PathWalker::start(PathEnd::Start, lone()),
        )
    };
    let walker = Spawn::of(walker_type, (0, 0, 0))
        .parts(on_path())
        .place(&mut game);
    Spawn::of(post_type, (0, 0, 3)).place(&mut game);
    assert_eq!(walker.get(), 0);

    // It thinks in tick 0, off the path to the post 3 m away, there in tick 2, and stays: the
    // path no longer draws it to its next waypoint. Its think in tick 8 sends it back to it.
    let mut steps = Vec::new();
    for _ in 0..8 {
        game.step_with(&[]);
        steps.push(game.part::<Position>(walker).get());
    }
    let post_at = Vec3::from((0, 0, 3));
    assert_eq!(
        steps,
        [
            Vec3::from((0, 0, 1)),
            Vec3::from((0, 0, 2)),
            post_at,
            post_at,
            post_at,
            post_at,
            post_at,
            post_at
        ]
    );
    assert!(
        game.try_part::<PathWalker>(walker)
            .copied()
            .unwrap()
            .is_left()
    );
    game.step_with(&[]);
    assert!(
        !game
            .try_part::<PathWalker>(walker)
            .copied()
            .unwrap()
            .is_left()
    );
    assert_eq!(
        game.part::<Destination>(walker).get(),
        Some(Vec3::from((4, 0, 0)))
    );

    // A player's move leaves the path too, as every order applies alike: a walker of player 0
    // on the path, ordered off it, walks there and no longer follows the path.
    let parts = (on_path(), Owner::new(PlayerSlot::new(0)));
    let led = Spawn::of(led_type, (0, 0, 0)).parts(parts).place(&mut game);
    game.step_with(&[(PlayerSlot::new(0), &move_to(led, -3, 0))]);
    assert!(game.try_part::<PathWalker>(led).copied().unwrap().is_left());
    assert_eq!(
        game.part::<Destination>(led).get(),
        Some(Vec3::from((-3, 0, 0)))
    );
}

#[test]
fn a_walker_follows_its_path_in_its_direction_and_past_its_end_as_the_path_is_walked() {
    let waypoints = [
        Vec3::from((0, 0, 0)),
        Vec3::from((4, 0, 0)),
        Vec3::from((4, 0, 4)),
    ];
    let paths = Paths::walked([
        ("mid", &waypoints[..], PathWalk::Once),
        ("loop", &waypoints[..], PathWalk::Loop),
        ("beat", &waypoints[..], PathWalk::BackAndForth),
    ]);
    let mut game = orders_match_with_paths(paths);
    let walker = armed(&mut game, still_target(10), Some(meter()));
    let mut walk = |path, from, position, team| {
        let parts = WalkerOnPath::new(PathId::new(path), from, lone());
        Spawn::of(walker, position)
            .team(Team::new(team))
            .parts(parts)
            .place(&mut game)
    };
    let forward = walk(0, PathEnd::Start, (0, 0, 0), 0);
    let backward = walk(0, PathEnd::End, (4, 0, 4), 1);
    let looped = walk(1, PathEnd::Start, (0, 0, 0), 0);
    let beat = walk(2, PathEnd::Start, (0, 0, 0), 0);

    // Each walks a meter a tick along the waypoints in its direction, reaching the last as tick 7
    // ends. In tick 8 the walks once stay; the walk back and forth turns, a meter a tick back
    // towards (4, 0), its waypoint before the last; the loop turns towards the first again.
    let walked: Vec<_> = (0..10)
        .map(|_| {
            game.step_with(&[]);
            [forward, backward, beat].map(|unit| game.part::<Position>(unit).get())
        })
        .collect();
    assert_eq!(
        walked,
        [
            [(1, 0, 0), (4, 0, 3), (1, 0, 0)],
            [(2, 0, 0), (4, 0, 2), (2, 0, 0)],
            [(3, 0, 0), (4, 0, 1), (3, 0, 0)],
            [(4, 0, 0), (4, 0, 0), (4, 0, 0)],
            [(4, 0, 1), (3, 0, 0), (4, 0, 1)],
            [(4, 0, 2), (2, 0, 0), (4, 0, 2)],
            [(4, 0, 3), (1, 0, 0), (4, 0, 3)],
            [(4, 0, 4), (0, 0, 0), (4, 0, 4)],
            [(4, 0, 4), (0, 0, 0), (4, 0, 3)],
            [(4, 0, 4), (0, 0, 0), (4, 0, 2)],
        ]
        .map(|units| units.map(Vec3::from))
    );
    let looping = game.part::<PathWalker>(looped);
    assert_eq!((looping.next(), looping.walks_from()), (0, PathEnd::Start));
    let beating = game.part::<PathWalker>(beat);
    assert_eq!((beating.next(), beating.walks_from()), (1, PathEnd::End));
    // Each reached its last waypoint once, in tick 8, and joined the arrivals by stable id, which
    // no mode answers here.
    let arrivals: Vec<_> = game.resource::<PathArrivals>().0.iter().copied().collect();
    let arrival = |id, path| PathArrival {
        id,
        path: PathId::new(path),
    };
    assert_eq!(
        arrivals,
        [
            arrival(forward, 0),
            arrival(backward, 0),
            arrival(looped, 1),
            arrival(beat, 2)
        ]
    );
}
