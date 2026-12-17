use std::num::NonZeroI64;

use campfire_units::internals::Spawn;
use campfire_units::{AccelStep, DashTo, ForcedMove, ForcedStep, MoveStep, UnitTypeCore};
use campfire_values::TypeScope;

use super::*;

/// 1.5.
const ONE_HALF: Num = Num::from_bits(3 << 23);

/// A tread of Zero Hour's at `at`, facing x, driving to `to`: 3 m a tick, turning 90° a tick,
/// gaining `accel` m a tick each tick and braking 1.5, at whatever rate the match ticks.
fn tread(game: &mut Match, at: (i32, i32, i32), to: Vec3, accel: Num) -> StableId {
    let tread = Units::type_named(game, "tread").unwrap_or_else(|| {
        let tread = Units::load_type(game, TypeScope::Mode, "tread", &UnitTypeCore::default());
        let hz = NonZeroI64::from(game.resource::<MatchRate>().hz()).get();
        let braking = Num::from_bits(3 << 23) * (hz * hz);
        let locomotor = ZeroHourLocomotor::of(LocomotorAppearance::Treads, braking);
        Navigation::load_locomotor(game, tread, locomotor);
        tread
    });
    let body = BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), Layer::FIRST);
    let step = MoveStep::new(Num::int(3)).unwrap();
    let turn = TurnStep::new(Num::int(90)).unwrap();
    let accel = AccelStep::new(accel).unwrap();
    let id = Spawn::of(tread, at)
        .parts((
            body.at(Num::ZERO),
            Navigation::walker(step),
            turn,
            accel,
            ZeroHourDrive::default(),
            Turning::default(),
        ))
        .place(game);
    *game.part_mut::<Destination>(id) = Destination::to(Some(to));
    id
}

#[test]
fn a_tread_drives_to_its_goal_brakes_lands_on_it_and_stops() {
    // From a stop, 1.5 m, then 3 m a tick; 3.5 m short, within its slow-down of
    // (3 / 1.5) × (3 / 1.5) = 4 m, it brakes to 1.5 and stands; braking on, it lands 1.5 m a tick
    // toward its goal, faster than its least landing speed, a cell a second; within its meter of
    // close enough, it stands on its goal and has arrived; then its drive stops.
    let mut game = walk_match();
    let mut client = Match::builder(&[Capability::Navigation])
        .role(Role::Client)
        .build();
    Navigation::walker_type(&mut client);
    // On open ground, so walkers steer and count how stuck they are.
    for game in [&mut game, &mut client] {
        Navigation::load_open_pathing(game, Num::ONE, [-8, -8], [28, 8], [ground(Num::HALF)]);
    }
    let id = tread(&mut game, (0, 0, 0), Vec3::from((20, 0, 0)), ONE_HALF);
    assert_eq!(
        tread(&mut client, (0, 0, 0), Vec3::from((20, 0, 0)), ONE_HALF),
        id
    );
    let stuck_after = Progress::stuck_after(*game.resource::<MatchRate>());
    // Its point each tick, in half meters.
    let halves = [3, 9, 15, 21, 27, 33, 33, 36, 39, 40];
    for (tick, halves) in (1..).zip(halves) {
        game.step();
        client.step();
        let at = game.part::<Position>(id).get();
        assert_eq!(
            at,
            Vec3::new(Num::HALF * halves, Num::ZERO, Num::ZERO),
            "tick {tick}"
        );
        // It comes nearer by half its speed each tick it moves, so it is never stuck as it
        // gathers speed or brakes.
        assert!(
            game.part::<Progress>(id).stuck_ticks() < stuck_after,
            "tick {tick}"
        );
        // A client drives its mover as its server does, and it goes straight.
        assert_eq!(client.part::<Position>(id).get(), at, "tick {tick}");
        assert_eq!(
            client.part::<ZeroHourDrive>(id),
            game.part::<ZeroHourDrive>(id)
        );
        assert_eq!(game.part::<Turning>(id), &Turning::Straight);
        assert_eq!(client.part::<Turning>(id), game.part::<Turning>(id));
        if tick == 7 {
            // Mid-brake, its velocity of 1.5 m a tick survives a save and a restore.
            assert_eq!(
                game.part::<ZeroHourDrive>(id).velocity(),
                [Num::from_bits(3 << 23), Num::ZERO]
            );
            let mut restored = walk_match();
            tread(&mut restored, (0, 0, 0), Vec3::from((20, 0, 0)), ONE_HALF);
            Release::restore_into(&game, &mut restored);
        }
    }
    assert_eq!(game.part::<Destination>(id).get(), None);
    game.step();
    assert_eq!(game.part::<Position>(id).get(), Vec3::from((20, 0, 0)));
    assert_eq!(game.part::<ZeroHourDrive>(id).velocity(), [Num::ZERO; 2]);
}

#[test]
fn a_forced_move_hands_its_mover_the_velocity_of_its_step() {
    // A dash of 2 m a tick carries a tread from the origin to (6, 0, 0) in ticks 0 to 2, its
    // velocity each tick its step's, 2 m along x; it then drives on along its route from 2 m a
    // tick, 3 m on in tick 3, gaining the 1 m its step of 3 lacks, within its 1.5, where from a
    // stop it would drive 1.5 m (04-capabilities/navigation.md, A forced move hands its mover
    // its velocity).
    let mut game = walk_match();
    Navigation::load_open_pathing(&mut game, Num::ONE, [-8, -8], [28, 8], [ground(Num::HALF)]);
    let id = tread(&mut game, (0, 0, 0), Vec3::from((20, 0, 0)), ONE_HALF);
    let dash = ForcedMove::Dash {
        to: DashTo::Point(Vec3::from((6, 0, 0))),
        step: ForcedStep::new(Num::int(2)).unwrap(),
    };
    game.insert_parts(id, dash);
    let mut moves = Vec::new();
    for _ in 0..5 {
        game.step();
        let velocity = game.part::<ZeroHourDrive>(id).velocity();
        moves.push((game.part::<Position>(id).get().x, velocity));
    }
    let along = |x: i64, speed: i64| (Num::int(x), [Num::int(speed), Num::ZERO]);
    let expected = [
        along(2, 2),
        along(4, 2),
        along(6, 2),
        along(9, 3),
        along(12, 3),
    ];
    assert_eq!(moves, expected);
}

#[test]
fn a_mover_that_gathers_speed_slowly_is_not_stuck() {
    // Gaining a sixteenth of a meter a tick each tick, it comes nearer by 1/16, 2/16, … in its
    // first ticks, far less than half its step of 3 m, but never less than half its speed: it is
    // never stuck, as a walker of its step would be after `Progress::stuck_after` ticks. An enemy
    // of 9 m that stands across the ground's whole width on its way then brakes it to a stop,
    // touching it, 9.5 m from its center, and from then on it is stuck by its whole step, so it
    // counts a stuck tick each tick (04-capabilities/navigation.md, A walker brakes behind a unit
    // that blocks it).
    let mut game = walk_match();
    Navigation::load_open_pathing(&mut game, Num::ONE, [-8, -8], [28, 8], [ground(Num::HALF)]);
    let slow = Num::from_bits(1 << 20);
    let id = tread(&mut game, (0, 0, 0), Vec3::from((20, 0, 0)), slow);
    let stuck_after = Progress::stuck_after(*game.resource::<MatchRate>());
    for tick in 1..=2 * stuck_after {
        game.step();
        assert_eq!(game.part::<Progress>(id).stuck_ticks(), 0, "tick {tick}");
    }
    // In n ticks it drove (1 + 2 + … + n) / 16 m, n(n + 1) / 32.
    let n = i64::from(2 * stuck_after);
    let moved = Num::from_bits((n * (n + 1) / 2) << 20);
    assert_eq!(
        game.part::<Position>(id).get(),
        Vec3::new(moved, Num::ZERO, Num::ZERO)
    );
    let ahead = Vec3::new(moved + Num::int(11), Num::ZERO, Num::ZERO);
    let body = BodyForm::new(BodyShape::circle(Num::int(9)).unwrap(), Layer::FIRST);
    let walker = Navigation::walker(MoveStep::new(Num::ONE).unwrap());
    Spawn::named(&game, "tread", ahead)
        .team(Team::new(1))
        .parts((body.at(Num::ZERO), walker))
        .place(&mut game);
    let stopped = |game: &mut Match| {
        let at = game.part::<Position>(id).get();
        game.step();
        game.part::<Position>(id).get() == at
    };
    let mut ticks = 0;
    while !stopped(&mut game) {
        ticks += 1;
        assert!(ticks < stuck_after, "it stops within a stuck time");
    }
    let touching = game
        .part::<Position>(id)
        .get()
        .ground_offset(ahead)
        .length();
    assert_eq!(touching, Num::int(19) / 2);
    let stuck = game.part::<Progress>(id).stuck_ticks();
    game.step();
    assert_eq!(game.part::<Progress>(id).stuck_ticks(), stuck + 1);
}

#[test]
fn a_stuck_mover_moves_the_friend_that_brakes_it_off_its_route() {
    // A car of four wheels and 2 m at the origin facing x, its pivot 0.4 m behind its center,
    // turning 5° a tick, drives to (−20, 20), 135° off its facing, so it turns toward +z on its
    // arc. An idle friend of a meter stands at (2.8, 1.4), 26.57° to that side of its facing,
    // within the 33.69° in which a unit brakes it, and stays there as it turns. The car brakes to
    // a stop against it by tick 8 and stands stuck; it moves the friend off its way along its
    // facing, follows it as it goes, and drives on to its goal, at tick 75; with the friend left
    // where it stood, it arrived at tick 161 (04-capabilities/navigation.md, A stuck walker moves
    // the friend that brakes it).
    let mut game = walk_match();
    Navigation::load_open_pathing(
        &mut game,
        Num::ONE,
        [-28, -12],
        [12, 28],
        [ground(Num::ONE), ground(Num::int(2))],
    );
    let car = Units::load_type(&mut game, TypeScope::Mode, "car", &UnitTypeCore::default());
    let hz = NonZeroI64::from(game.resource::<MatchRate>().hz()).get();
    let braking = ONE_HALF * (hz * hz);
    let mut locomotor = ZeroHourLocomotor::of(LocomotorAppearance::FourWheels, braking);
    locomotor.pivot = -Num::int(2) / 5;
    Navigation::load_locomotor(&mut game, car, locomotor);
    let body = BodyForm::new(BodyShape::circle(Num::int(2)).unwrap(), Layer::FIRST);
    let goal = Vec3::from((-20, 0, 20));
    let id = Spawn::of(car, (0, 0, 0))
        .parts((
            body.at(Num::ZERO),
            Navigation::walker(MoveStep::new(Num::ONE).unwrap()),
            TurnStep::new(Num::int(5)).unwrap(),
            AccelStep::new(ONE_HALF).unwrap(),
            ZeroHourDrive::default(),
            Turning::default(),
        ))
        .place(&mut game);
    *game.part_mut::<Destination>(id) = Destination::to(Some(goal));
    let at = Vec3::new(Num::int(14) / 5, Num::ZERO, Num::int(7) / 5);
    let friend = Navigation::walker_at(&mut game, at)
        .circle(Num::ONE)
        .walks(Num::QUARTER, None)
        .place(&mut game);
    let mut arrived = None;
    for tick in 1..=200 {
        game.step();
        if tick == 1 {
            // From a stop it turns none of the 135° it wants, and turns right.
            assert_eq!(game.part::<Turning>(id), &Turning::Right);
        }
        if arrived.is_none() && game.part::<Destination>(id).get().is_none() {
            arrived = Some(tick);
        }
    }
    assert_eq!(arrived, Some(75));
    assert_eq!(game.part::<Position>(id).get(), goal);
    // Arrived, it holds its place and goes straight.
    assert_eq!(game.part::<Turning>(id), &Turning::Straight);
    assert_ne!(game.part::<Position>(friend).get(), at);
}
