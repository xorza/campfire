use std::num::NonZeroI64;
use std::sync::Arc;

use campfire_units::internals::Spawn;
use campfire_units::{
    AccelStep, CellSplit, DriveSet, FlightGoal, Ground, HeightGrid, MapSpace, MoveStep, OnWings,
    StatusTags, UnitTypeCore,
};
use campfire_values::TypeScope;

use super::*;

/// A flier of a meter's step a tick, of a flight at 8 m that climbs a meter a tick, airborne past
/// 3 m, on the air layer, at `at`, walking to `to`.
fn flier(game: &mut Match, at: (i32, i32, i32), to: Option<Vec3>) -> StableId {
    let flier = Units::type_named(game, "flier").unwrap_or_else(|| {
        let flier = Units::load_type(game, TypeScope::Mode, "flier", &UnitTypeCore::default());
        let hz = NonZeroI64::from(game.resource::<MatchRate>().hz()).get();
        let flight =
            FlightData::new(Num::int(8), FlightRise::Climb(Num::int(hz)), Num::int(3)).unwrap();
        Navigation::load_flight(game, flier, flight);
        flier
    });
    let body = BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), AIR);
    let step = MoveStep::new(Num::ONE).unwrap();
    let id = Spawn::of(flier, at)
        .parts((body.at(Num::ZERO), Navigation::walker(step)))
        .place(game);
    *game.part_mut::<Destination>(id) = Destination::to(to);
    id
}

/// The flier `id`'s place and whether it is an air target.
fn flown(game: &Match, id: StableId) -> (Vec3, bool) {
    let status = game.part::<StatusTags>(id).get();
    let tag = Navigation::AIR_TARGET.tag();
    (game.part::<Position>(id).get(), status.contains(tag))
}

#[test]
fn a_flier_climbs_to_its_height_at_its_rate_walks_in_the_plane_and_eases_over_the_ground() {
    // A ground of samples 10 m apart along x: flat at 0 m to x = 10, rising 2 m a meter to 20 m
    // at x = 20, flat to x = 30, falling to 0 m at x = 40, flat past it.
    let mut game = walk_match();
    let samples = [0, 0, 20, 20, 0];
    let rows = [samples, samples].concat();
    let grid = HeightGrid::new([Num::ZERO; 2], Num::int(10), Num::ONE, 5, rows).unwrap();
    let ground = Ground::new(grid, CellSplit::ZeroTwo, None).unwrap();
    MapBook::amend(&mut game, |_, map| {
        map.space = Arc::new(MapSpace::Planar(ground));
    });
    // From the origin to (45, 0, 0), a meter a tick in the plane, so it stands at x = t after
    // tick t, whatever its height, until it arrives in tick 45.
    let id = flier(&mut game, (0, 0, 0), Some(Vec3::from((45, 0, 0))));
    let mut ticks = vec![(Vec3::ZERO, false)];
    for _ in 0..51 {
        game.step();
        ticks.push(flown(&game, id));
    }
    let at = |x: i32, height: i32| Vec3::from((x, height, 0));
    for (tick, place, target) in [
        // It climbs a meter a tick from the ground: an air target from 4 m up, past its 3 m.
        (3, at(3, 3), false),
        (4, at(4, 4), true),
        (8, at(8, 8), true),
        (10, at(10, 8), true),
        // The ground rises 2 m a tick under it as it climbs 1: 8 m in the world after tick 10,
        // 13 after tick 15 over ground of 10, 3 m above it.
        (14, at(14, 4), true),
        (15, at(15, 3), false),
        // Over ground of 16 m at tick 18 it stands on it, and climbs no faster than the ground
        // rises: on it at 18 and 20 m too.
        (18, at(18, 0), false),
        (20, at(20, 0), false),
        // Over the flat it climbs back, to 28 m in the world after tick 28.
        (28, at(28, 8), true),
        // The ground falls 2 m a tick as it sinks 1: 27 m after tick 31 over 18 m, 9 above.
        (31, at(31, 9), true),
        (40, at(40, 18), true),
        // Arrived at tick 45, it sinks on to 8 m above the ground at tick 50, and holds there.
        (45, at(45, 13), true),
        (50, at(45, 8), true),
        (51, at(45, 8), true),
    ] {
        assert_eq!(ticks[tick], (place, target), "tick {tick}");
    }
    assert_eq!(game.part::<Altitude>(id).get(), Num::int(8));
}

#[test]
fn a_flier_of_lift_climbs_brakes_holds_and_lands_by_its_forces_and_drives_by_its_hover() {
    // A lift of 4 against a gravity of 2 a tick squared, at 8 m, from the ground: it lifts its
    // whole 4 to 2, then to 4 m a tick, at 2 and 6 m; at 4 a tick its braking distance by
    // gravity, 16 / 2, passes the 2 it lacks, so it lifts none: 2 a tick to 8 m; there, rising 2,
    // it lifts none again and stands, and holds there, lifting gravity's 2.
    let mut game = walk_match();
    let lifted = Units::load_type(
        &mut game,
        TypeScope::Mode,
        "lifted",
        &UnitTypeCore::default(),
    );
    let hz = NonZeroI64::from(game.resource::<MatchRate>().hz()).get();
    let squared = |per_tick: i64| Num::int(per_tick * hz * hz);
    let lift = FlightLift::new(squared(4), squared(2)).unwrap();
    let flight = FlightData::new(Num::int(8), FlightRise::Lift(lift), Num::int(3)).unwrap();
    Navigation::load_flight(&mut game, lifted, flight);
    let hover = ZeroHourLocomotor::of(LocomotorAppearance::Hover, Num::int(hz * hz));
    Navigation::load_locomotor(&mut game, lifted, hover);
    Units::give_type(&mut game, lifted, AccelStep::new(Num::ONE).unwrap());
    let step = MoveStep::new(Num::int(3)).unwrap();
    Units::give_type(&mut game, lifted, step);
    let body = BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), AIR);
    let id = Spawn::of(lifted, (0, 0, 0))
        .parts((body.at(Num::ZERO), Navigation::walker(step)))
        .place(&mut game);
    let flight_of = |game: &mut Match, ticks: usize| {
        (0..ticks)
            .map(|_| {
                game.step();
                let altitude = game.part::<Altitude>(id);
                (altitude.get(), altitude.rate())
            })
            .collect::<Vec<_>>()
    };
    let rising = |pairs: &[(i64, i64)]| {
        pairs
            .iter()
            .map(|&(height, rise)| (Num::int(height), Num::int(rise)))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        flight_of(&mut game, 5),
        rising(&[(2, 2), (6, 4), (8, 2), (8, 0), (8, 0)])
    );
    // Landing on the ground it may push down by its lift: it wants 2 × −8 and lifts −4, falling
    // 6 a tick, to 2 m; past its braking distance by twice its net lift, 36 / 4, it brakes by 4,
    // lifting 6: −2 a tick, to the ground, where its landing ends and it stands.
    *game.part_mut::<FlightGoal>(id) = FlightGoal::Ground;
    assert_eq!(flight_of(&mut game, 3), rising(&[(2, -6), (0, -2), (0, 0)]));
    // Its hover drives it: from rest, a meter a tick its first tick, and two its next, toward a
    // place 100 m east.
    *game.part_mut::<FlightGoal>(id) = FlightGoal::Height;
    *game.part_mut::<Destination>(id) = Destination::to(Some(Vec3::from((100, 0, 0))));
    let mut xs = Vec::new();
    for _ in 0..2 {
        game.step();
        xs.push(game.part::<Position>(id).get().x);
    }
    assert_eq!(xs, [Num::ONE, Num::int(3)]);
}

#[test]
fn a_flier_spawned_in_the_air_holds_the_tags_of_its_height_as_it_spawns() {
    // Before any tick: 8 m up, past its airborne 3 m, an air target, and a winged one on its
    // wings too; at 3 m, not past it, neither; on the ground, neither.
    let wings = |game: &Match, id| {
        let status = game.part::<StatusTags>(id).get();
        status.contains(OnWings::TAG.tag())
    };
    let mut game = walk_match();
    let high = flier(&mut game, (0, 8, 0), None);
    let low = flier(&mut game, (5, 3, 0), None);
    assert_eq!([flown(&game, high).1, wings(&game, high)], [true, false]);
    assert!(!flown(&game, low).1);
    let mut game = walk_match();
    let high = winged(&mut game, (10, 8, 0), None);
    let low = winged(&mut game, (15, 0, 0), None);
    assert_eq!([flown(&game, high).1, wings(&game, high)], [true, true]);
    assert_eq!([flown(&game, low).1, wings(&game, low)], [false, false]);
}

/// A winged flier of a meter's step a tick, turning 90° a tick, of a flight at 8 m that climbs a
/// meter a tick, airborne past 3 m, of wings that circle 4 m round the place they hold at half a
/// meter a tick, on the air layer, at `at`, walking to `to`.
fn winged(game: &mut Match, at: (i32, i32, i32), to: Option<Vec3>) -> StableId {
    let winged = Units::type_named(game, "winged").unwrap_or_else(|| {
        let winged = Units::load_type(game, TypeScope::Mode, "winged", &UnitTypeCore::default());
        let hz = NonZeroI64::from(game.resource::<MatchRate>().hz()).get();
        let wings = WingsData::new(Num::int(hz) / Num::int(2), Num::int(4)).unwrap();
        let flight =
            FlightData::new(Num::int(8), FlightRise::Climb(Num::int(hz)), Num::int(3)).unwrap();
        Navigation::load_flight(game, winged, flight.winged(wings));
        winged
    });
    let body = BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), AIR);
    let step = MoveStep::new(Num::ONE).unwrap();
    let turn = TurnStep::new(Num::int(15)).unwrap();
    let id = Spawn::of(winged, at)
        .parts((body.at(Num::ZERO), Navigation::walker(step), turn))
        .place(game);
    *game.part_mut::<Destination>(id) = Destination::to(to);
    id
}

#[test]
fn a_winged_flier_of_a_locomotor_gathers_speed_by_it_and_circles_at_its_sets_least() {
    // On its wings 8 m up, facing its goal 100 m east, it gains a meter a tick each tick to its 3,
    // where the flight's kinematic wings fly at 3 from the start: 1, 3, 6 and 9 m on.
    let mut game = walk_match();
    let wing = Units::load_type(&mut game, TypeScope::Mode, "wing", &UnitTypeCore::default());
    let hz = NonZeroI64::from(game.resource::<MatchRate>().hz()).get();
    let wings = WingsData::new(Num::int(hz) / Num::int(2), Num::int(4)).unwrap();
    let flight =
        FlightData::new(Num::int(8), FlightRise::Climb(Num::int(hz)), Num::int(3)).unwrap();
    Navigation::load_flight(&mut game, wing, flight.winged(wings));
    // Its way home's set flies at least a meter a tick, its own half that.
    let own = ZeroHourLocomotor::of(LocomotorAppearance::Wings, Num::int(hz * hz));
    let locomotor = ZeroHourLocomotor {
        min_speed: Num::int(hz) / Num::int(2),
        home: Some(LocomotorSet {
            min_speed: Num::int(hz),
            ..own.own()
        }),
        ..own
    };
    Navigation::load_locomotor(&mut game, wing, locomotor);
    let step = MoveStep::new(Num::int(3)).unwrap();
    Units::give_type(&mut game, wing, step);
    Units::give_type(&mut game, wing, AccelStep::new(Num::ONE).unwrap());
    // It does not turn, so its velocity lies along its facing.
    Units::give_type(&mut game, wing, TurnStep::new(Num::ZERO).unwrap());
    let body = BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), AIR);
    let spawn = |game: &mut Match, z: i32| {
        let id = Spawn::of(wing, (0, 8, z))
            .parts((body.at(Num::ZERO), Navigation::walker(step)))
            .place(game);
        *game.part_mut::<Destination>(id) = Destination::to(Some(Vec3::from((100, 0, z))));
        id
    };
    let id = spawn(&mut game, 0);
    let mut xs = Vec::new();
    for _ in 0..4 {
        game.step();
        xs.push(game.part::<Position>(id).get().x);
    }
    assert_eq!(xs, [1, 3, 6, 9].map(Num::int));
    // With no goal it flies for the place it holds, slowing by its braking of a meter a tick each
    // tick to its least: its own half a meter a tick, or the meter of its way home's set as it
    // flies home, as `maintainCurrentPositionWings` flies at its current locomotor's `MinSpeed`.
    let mut circled = Vec::new();
    for (home, z) in [(false, 50), (true, -50)] {
        let id = spawn(&mut game, z);
        game.steps(4);
        *game.part_mut::<Destination>(id) = Destination::to(None);
        if home {
            let tags = StatusTags::from([OnWings::TAG, DriveSet::HOME]);
            game.insert_parts(id, tags);
        }
        game.steps(10);
        circled.push(game.part::<ZeroHourDrive>(id).velocity());
    }
    assert_eq!(circled, [[Num::HALF, Num::ZERO], [Num::ONE, Num::ZERO]]);
}

#[test]
fn a_winged_flier_never_stands_in_the_air_and_circles_the_place_it_holds() {
    // From the origin, facing x, to (10, 0, 0) ahead: on the ground it walks as a walker, a meter
    // a tick, and climbs a meter a tick, an air target after tick 4, so on its wings from tick 5;
    // it reaches its goal within its circling radius of 4 m at x = 6 in tick 6, holds that place
    // and circles it at half a meter a tick (04-capabilities/navigation.md, A jet flies on wings).
    let mut game = walk_match();
    let id = winged(&mut game, (0, 0, 0), Some(Vec3::from((10, 0, 0))));
    let mut places = vec![Vec3::ZERO];
    let mut facings = vec![Num::ZERO];
    for tick in 1..=52 {
        // Sent back to (−10, 0, 0) in tick 41, it flies at its meter a tick again.
        if tick == 41 {
            *game.part_mut::<Destination>(id) = Destination::to(Some(Vec3::from((-10, 0, 0))));
        }
        game.step();
        places.push(game.part::<Position>(id).get());
        facings.push(game.part::<Facing>(id).degrees());
        if tick <= 6 {
            let meters = i32::try_from(tick).unwrap();
            assert_eq!(places[tick], Vec3::from((meters, meters, 0)), "tick {tick}");
        }
    }
    assert_eq!(
        game.part::<Destination>(id).get(),
        Some(Vec3::from((-10, 0, 0)))
    );
    let held = game.part::<HeldPlace>(id).get();
    assert_eq!(held, Vec3::from((10, 0, 0)));
    // The circle's point 157.5° round from its bearing to the place lies off its facing, so it
    // turns its whole 15° a tick toward it for five ticks: 15°, 30°, 45°, 60°, 75°.
    for (tick, facing) in (7..=11).zip([15, 30, 45, 60, 75]) {
        assert_eq!(facings[tick], Num::int(facing), "tick {tick}");
    }
    // Across the place from where it arrived, 3.8 m off on its circle, in tick 30.
    let across = |text: &str| text.parse::<Num>().unwrap();
    assert_eq!(
        places[30],
        Vec3::new(
            across("13.7954905033111572265625"),
            Num::int(8),
            across("0.0683486461639404296875")
        )
    );
    // It never stands in the air: each tick it moves its least speed's half meter round the
    // place, then its meter toward its new goal, and turns at most its 15°; the step's sine and
    // cosine round each to 2⁻²⁴, so its length lies within 2⁻²⁰ of the speed.
    let rounding = Num::from_bits(16);
    for tick in 7..=52 {
        let speed = if tick <= 40 { Num::HALF } else { Num::ONE };
        let moved = places[tick - 1].ground_offset(places[tick]).length();
        assert!(speed - rounding <= moved, "tick {tick}: {moved}");
        assert!(moved <= speed + rounding, "tick {tick}: {moved}");
        let turned = Facing::of(facings[tick - 1]).apart(Facing::of(facings[tick]));
        assert!(turned <= Num::int(15), "tick {tick}: {turned}");
    }
}
