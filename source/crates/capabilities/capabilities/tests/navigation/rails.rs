//! Railcars that run along the map's rail, stop at its stops, and strike what they meet
//! (04-capabilities/navigation.md, A railcar's place is its distance along its rail).

use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::world::World;
use campfire_abilities::Abilities;
use campfire_capabilities::Match;
use campfire_capabilities::internals::*;
use campfire_common::Ticks;
use campfire_declarations::Role;
use campfire_declarations::internals::BookLoad;
use campfire_math::{Num, Vec3};
use campfire_names::{Filter, MatchNames};
use campfire_navigation::{
    CrushSpec, Gait, Navigation, Offstage, OnRail, RailBook, RailDrive, RailEngineSpec,
    RailLineData, RailRun, RailStrikeSpec, RailcarSpec, Rolling, UnitNavigationData,
};
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{Capability, Position, SimWorld, StableId};
use campfire_stats::Stats;
use campfire_units::internals::Spawn;
use campfire_units::{BodyForm, BodyShape, Facing, Layer, MapBook, MapPoint, UnitTypeCore, Units};
use campfire_values::{TagSet, Team, TypeScope, UnitTags, UnitType};

use super::crush::crush_action;

/// The engine's and the cars' types of a match of rails.
#[derive(Debug, Clone, Copy)]
struct Trains {
    engine: UnitType,
    car: UnitType,
}

/// A railcar's type of 4 m, 2 m wide, that loses half its step each tick it coasts and stands
/// below a quarter of a meter a tick, struck as `strikes` says.
const fn railcar(engine: Option<RailEngineSpec>, strikes: Vec<RailStrikeSpec>) -> RailcarSpec {
    RailcarSpec {
        length: Num::int(4),
        friction: Num::HALF,
        rest: Num::QUARTER,
        engine,
        strikes,
    }
}

impl Trains {
    /// A match of one rail along x, of the points (0, 0), (10, 0) and (30, 0), a stop at the
    /// second, and of the types of an engine, which runs a meter a tick at once, stops at once,
    /// waits 3 ticks and leaves while it is not `held`, and of a car; each strikes enemies at a
    /// meter a tick, and units that are no enemy at two.
    fn load() -> (Match, Self) {
        let declared = [
            Capability::Stats,
            Capability::Combat,
            Capability::Navigation,
            Capability::Abilities,
        ];
        let mut game = Match::builder(&declared).players(2).build();
        Units::name_kinds(&mut game, &["true"], &["health", "mana", "rage"], &["gold"]);
        Units::declare_tags(&mut game, ["held"]);
        Abilities::load_types(&mut game);
        Abilities::load_stats(&mut game);
        let action = crush_action(&mut game);
        let strikes: Vec<_> = [("enemies", Num::ONE), ("all", Num::int(2))]
            .map(|(units, step)| RailStrikeSpec {
                units: Filter::of_match(&game, units),
                step,
                action,
            })
            .into();
        let engine = RailEngineSpec {
            top: Num::ONE,
            gain: Num::ONE,
            growth: Num::ZERO,
            start: Num::ONE,
            braking: Num::ONE,
            wait: Ticks::new(3),
            leaves: Some(Filter::of_match(&game, "all:!held")),
        };
        // A type that crushes, as a mode of trains has tanks too: the strikes run after the crushes.
        let tank = Units::load_type(&mut game, TypeScope::Mode, "tank", &UnitTypeCore::default());
        let crushes = Filter::of_match(&game, "enemies");
        Units::give_type(&mut game, tank, CrushSpec { crushes, action });
        let mut railcar_type = |name: &str, spec: RailcarSpec| {
            let core = UnitTypeCore::default();
            let unit_type = Units::load_type(&mut game, TypeScope::Mode, name, &core);
            Units::give_type(&mut game, unit_type, body());
            Units::give_type(&mut game, unit_type, spec);
            unit_type
        };
        let trains = Self {
            engine: railcar_type("engine", railcar(Some(engine), strikes.clone())),
            car: railcar_type("railcar", railcar(None, strikes)),
        };
        let line = RailLineData {
            points: [0, 10, 30].map(|x| MapPoint::ground(x, 0)).to_vec(),
            closed: false,
            stops: vec![1],
            covered: Vec::new(),
        };
        let lines = RailBook::of_lines(game.resource::<MapBook>(), vec![line]);
        lines.load_into(&mut game);
        (game, trains)
    }

    /// An engine of team 0 with its front at `front`, and `cars` cars behind it.
    fn train(self, game: &mut Match, front: i64, cars: u32) -> Vec<StableId> {
        let mut engine = None;
        (0..=cars)
            .map(|place| {
                let unit_type = if place == 0 { self.engine } else { self.car };
                let unit = Spawn::of(unit_type, (0, 0, 0))
                    .parts((body().at(Num::ZERO), Facing::of(Num::ZERO)))
                    .place(game);
                let engine = *engine.get_or_insert(unit);
                let front = Num::int(front - 4 * i64::from(place));
                let parts = (
                    OnRail::new(0, engine, place),
                    RailRun::placed(front, place == 0),
                );
                game.insert_parts(unit, parts);
                unit
            })
            .collect()
    }
}

/// A railcar's box, 4 m along it and 2 m across.
fn body() -> BodyForm {
    let shape = BodyShape::box_sized([4, 2].map(Num::int)).unwrap();
    BodyForm::new(shape, Layer::FIRST)
}

/// Where the center of `unit` stands along x, whether it rolls and whether it is off its rail.
fn stands(game: &Match, unit: StableId) -> (Num, bool, bool) {
    let at = game.part::<Position>(unit).get();
    assert_eq!(at.z, Num::ZERO);
    (
        at.x,
        game.try_part::<Rolling>(unit).is_some(),
        game.try_part::<Offstage>(unit).is_some(),
    )
}

#[test]
fn a_train_stops_at_its_rails_stop_waits_till_it_may_leave_and_leaves_the_match_at_its_end() {
    let (mut game, trains) = Trains::load();
    let [engine, car] = trains.train(&mut game, 0, 1)[..] else {
        panic!("an engine and a car");
    };
    let (rolls, stood) = (true, false);
    let (on, off) = (false, true);
    // The engine's front is a meter on each tick, its rear 4 m behind, where the car's front is.
    // After tick 3 both rears are before the rail's start, so both are off it, each end of them
    // past it held at it: the engine's center halfway from 0 to 3 m.
    game.steps(3);
    let half = Num::HALF;
    assert_eq!(stands(&game, engine), (Num::ONE + half, rolls, off));
    assert_eq!(stands(&game, car), (Num::ZERO, rolls, off));
    // After tick 4 the engine stands on it whole, its center at 2 m, and after tick 8 the car.
    game.step();
    assert_eq!(stands(&game, engine), (Num::int(2), rolls, on));
    assert_eq!(stands(&game, car), (Num::ZERO, rolls, off));
    game.steps(4);
    assert_eq!(stands(&game, car), (Num::int(2), rolls, on));
    // In tick 14 the engine's rear reaches the stop at 10 m, and in tick 15 it stands, its front
    // at 14 m and the car's at 10 m. It waits from that tick's start on, 3 ticks.
    game.steps(6);
    assert_eq!(stands(&game, engine), (Num::int(12), rolls, on));
    let stops_at = game.now();
    game.step();
    assert_eq!(stands(&game, engine), (Num::int(12), stood, on));
    assert_eq!(stands(&game, car), (Num::int(8), stood, on));
    let waits = RailDrive::Waits(stops_at.after(Ticks::new(3)));
    assert_eq!(game.part::<RailRun>(engine).drive, waits);
    // Held, it stands on once its wait is over; let go, it leaves in the next tick, a meter on.
    let held = game.resource::<MatchNames>().tags().named("held").unwrap();
    let tagged = |tags| UnitTags {
        tags,
        ..UnitTags::default()
    };
    game.insert_parts(engine, tagged(TagSet::from([held])));
    game.steps(6);
    assert_eq!(stands(&game, engine), (Num::int(12), stood, on));
    game.insert_parts(engine, tagged(TagSet::NONE));
    game.step();
    assert_eq!(stands(&game, engine), (Num::int(13), rolls, on));
    assert_eq!(stands(&game, car), (Num::int(9), rolls, on));
    // Its front at 15 m, its rear passes the end at 30 m in 19 ticks more, where it is off it,
    // the car still on the rail; the car's does 4 ticks later, and both leave the match.
    game.steps(19);
    assert_eq!(stands(&game, engine), (Num::int(30), rolls, off));
    assert_eq!(stands(&game, car), (Num::int(28), rolls, on));
    game.steps(3);
    assert!(game.entity_of(engine).is_some());
    game.step();
    assert!(game.entity_of(engine).is_none());
    assert!(game.entity_of(car).is_none());
}

#[test]
fn an_engine_that_waited_leaves_in_the_tick_its_wait_ends() {
    // Placed a tick short of its stop, with no tag that holds it: it rolls tick 1, stands from
    // tick 2 on, whose start its wait counts from, so ticks 3 and 4 too, and rolls in tick 5.
    let (mut game, trains) = Trains::load();
    let engine = trains.train(&mut game, 13, 0)[0];
    let centers: Vec<_> = (0..6)
        .map(|_| {
            game.step();
            stands(&game, engine).0
        })
        .collect();
    assert_eq!(centers, [12, 12, 12, 12, 13, 14].map(Num::int));
}

#[test]
fn a_car_whose_car_ahead_is_gone_coasts_with_those_behind_it_to_a_stand() {
    let (mut game, trains) = Trains::load();
    // An engine past the stop, its front at 20 m, and two cars, their fronts at 16 and 12 m.
    let [engine, first, second] = trains.train(&mut game, 20, 2)[..] else {
        panic!("an engine and two cars");
    };
    game.step();
    assert_eq!(stands(&game, first).0, Num::int(15));
    let entity = game.entity_of(engine).unwrap();
    game.despawn(entity);
    // The first loses half its step a tick: a half, then a quarter, then, below a quarter, all; so
    // it stands 0.75 m on, and the second behind it, drawn by it.
    game.step();
    assert_eq!(game.part::<RailRun>(first).drive, RailDrive::Coasts);
    assert_eq!(game.part::<RailRun>(second).drive, RailDrive::Pulled);
    assert_eq!(
        stands(&game, first),
        (Num::int(15) + Num::HALF, true, false)
    );
    game.steps(5);
    let on = Num::HALF + Num::QUARTER;
    assert_eq!(stands(&game, first), (Num::int(15) + on, false, false));
    assert_eq!(stands(&game, second), (Num::int(11) + on, false, false));
}

#[test]
fn a_railcar_strikes_the_enemies_its_body_meets_and_pushes_what_drives_out_of_its_way() {
    let (mut game, trains) = Trains::load();
    let [soldier, truck] = [("soldier", Gait::Step), ("truck", Gait::Drive)].map(|(name, gait)| {
        let core = UnitTypeCore::default();
        let unit_type = Units::load_type(&mut game, TypeScope::Mode, name, &core);
        let moves = UnitNavigationData::new(gait, Num::ONE).unwrap();
        Units::give_type(&mut game, unit_type, moves);
        unit_type
    });
    let train = trains.train(&mut game, 14, 1);
    let caster = Units::type_named(&game, "caster").unwrap();
    let circle = BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), Layer::FIRST);
    let mut post = |team: u8, x: i64, z: i64| {
        let at = Vec3::new(Num::int(x), Num::ZERO, Num::int(z));
        Spawn::of(caster, at)
            .team(Team::new(team))
            .parts(circle.at(Num::ZERO))
            .place(&mut game)
    };
    // An enemy of half a meter at (22, 0): the engine's body, 4 m back from its front, overlaps it
    // while its front is past 21.5 m and its rear short of 22.5, at fronts 22 to 26, and the car's
    // the 5 ticks from 26 on: 10 strikes of 1. A friend there only the second strike selects, at a
    // step the train never reaches; and an enemy 2 m beside the rail no body meets, as theirs ends
    // 1 m off it.
    let met = post(1, 22, 0);
    let friend = post(0, 22, 0);
    let beside = post(1, 22, 2);
    // A truck, which drives, and a soldier, which steps, of the train's own team, each a circle of
    // half a meter, at (18, −1.25) and (18, 1.25), a quarter of a meter in the body that passes: the
    // truck is pushed a quarter of the way out of it in each tick they overlap, but the soldier
    // stands.
    let z = Num::ONE + Num::QUARTER;
    let mut walker = |unit_type: UnitType, z: Num| {
        Navigation::walker_of(unit_type, Vec3::new(Num::int(18), Num::ZERO, z))
            .circle(Num::HALF)
            .walks(Num::QUARTER, None)
            .place(&mut game)
    };
    let soldier = walker(soldier, z);
    let truck = walker(truck, -z);
    let z_of = |game: &Match, unit| game.part::<Position>(unit).get().z;
    // In the 4th tick the front stands at 18 m, where both are first met: 1.25 + 0.25 / 4, then
    // 1.3125 + 0.1875 / 4.
    game.steps(3);
    assert_eq!(z_of(&game, truck), -z);
    game.step();
    let sixteenth = Num::ONE / 16;
    assert_eq!(z_of(&game, truck), -z - sixteenth);
    game.step();
    assert_eq!(z_of(&game, truck), -z - sixteenth - sixteenth * 3 / 4);
    game.steps(18);
    assert_eq!(z_of(&game, soldier), z);
    assert_eq!(Stats::health(&game, met), 490);
    assert_eq!(Stats::health(&game, friend), 500);
    assert_eq!(Stats::health(&game, beside), 500);
    assert!(game.entity_of(train[0]).is_some());
}

#[test]
fn a_railcar_off_its_rail_meets_nothing_and_only_a_clients_match_holds_it_out_of_its_world() {
    // A car that stands, its front at 1 m and its rear before the rail's start, so its center at
    // half a meter, and one at 10 to 14 m, its center at 12. Beside each a circle of half a meter
    // stands a quarter of a meter in its body, whose side lies 1 m off the rail: the one on the
    // rail puts it out, to 1.5 m and a bit past, the push's slack, and the one off it leaves it.
    let (mut game, trains) = Trains::load();
    Navigation::walker_type(&mut game);
    let side = Num::ONE + Num::QUARTER;
    let [off, on] = [1, 14].map(|front| {
        let car = trains.train(&mut game, front, 0)[0];
        game.insert_parts(car, RailRun::placed(Num::int(front), false));
        car
    });
    game.step();
    assert_eq!(stands(&game, off), (Num::HALF, false, true));
    assert_eq!(stands(&game, on), (Num::int(12), false, false));
    let [by_off, by_on] = [Num::HALF, Num::int(12)].map(|x| {
        Navigation::walker_at(&mut game, Vec3::new(x, Num::ZERO, side))
            .circle(Num::HALF)
            .walks(Num::QUARTER, None)
            .place(&mut game)
    });
    game.steps(5);
    let z_of = |game: &Match, unit| game.part::<Position>(unit).get().z;
    assert_eq!(z_of(&game, by_off), side);
    assert_eq!(z_of(&game, by_on), Num::ONE + Num::HALF + Num::EPSILON);
    assert!(game.try_part::<Disabled>(off).is_none());

    let mut client = Match::builder(&[Capability::Navigation])
        .role(Role::Client)
        .build();
    Navigation::walker_type(&mut client);
    let car = Navigation::walker_at(&mut client, (0, 0, 0)).place(&mut client);
    client.insert_parts(car, Offstage);
    assert!(client.try_part::<Disabled>(car).is_some());
    let entity = client.entity_of(car).unwrap();
    client.entity_mut(entity).remove::<Offstage>();
    assert!(client.get::<Disabled>(entity).is_none());

    // A copy of the state alone, as a server's checkpoints keep, holds no match's facts and holds
    // the car as the server does.
    let mut copy = World::new();
    let car = copy.spawn(Offstage).id();
    copy.flush();
    assert!(copy.get::<Disabled>(car).is_none());
}
