use bevy_ecs::entity::Entity;
use campfire_actions::{ActionSlots, SlotKind};
use campfire_capabilities::Match;
use campfire_combat::internals::Armed;
use campfire_combat::{Barrels, Combat, OnDeath, Turret, TurretData, TurretPitchData, UnitOffset};
use campfire_common::DeclaredName;
use campfire_declarations::ById;
use campfire_math::{Num, Vec3};
use campfire_projectiles::*;
use campfire_sim::MatchRate;
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{SimComponent, SimWorld, StableId};
use campfire_stats::Stats;
use campfire_units::internals::Spawn;
use campfire_units::{BodyForm, BodyShape, Dead, Deck, Layer, MatchDecks, UnitTypeCore, Units};
use campfire_values::{Team, TypeScope, UnitType};

use crate::projectiles::{put, target, volley_match};

/// A missile of 30 m/s, 1 m a tick at the tests' 30 ticks a second, steered as `steer` says.
fn missile(steer: SteerData) -> ProjectileData {
    ProjectileData::flying_as(Num::int(30), ProjectileFlightData::Steered(steer))
}

/// A steer of `turn_rate` degrees a second that flies for 10 s and leaves at its missile's speed,
/// straight at once, with no lock and no cruise, tracking its target.
const fn steer(turn_rate: i64) -> SteerDataBuilder {
    SteerData::builder(SteerTurn::Rate(Num::int(turn_rate))).fuel_ms(10_000)
}

/// The unit types of a steering: a shooter of missiles of `data`, and targets of a body of 1 m,
/// of no height and 2 m tall.
#[derive(Debug, Clone, Copy)]
struct Steering {
    shooter: UnitType,
    round: UnitType,
    tall: UnitType,
}

impl Steering {
    fn place(game: &mut Match, data: &ProjectileData) -> Self {
        let missile = Units::load_type(game, TypeScope::Mode, "missile", &UnitTypeCore::default());
        Projectiles::load_type(game, missile, data);
        // 30 damage within 20 m, fired 2 ticks after the start of an attack every 300 ticks, so
        // one missile flies at a time.
        let shooter = Armed::melee(Num::int(100), Num::int(20), 2, 300, Num::int(30))
            .ranged(missile)
            .on_death(OnDeath::Stay)
            .load(game);
        let [round, tall] = [(); 2].map(|()| target().load(game));
        let circle = BodyShape::circle(Num::ONE).unwrap();
        Units::give_type(game, round, BodyForm::new(circle, Layer::FIRST));
        let raised = circle.raised(Num::int(2)).unwrap();
        Units::give_type(game, tall, BodyForm::new(raised, Layer::FIRST));
        Self {
            shooter,
            round,
            tall,
        }
    }

    /// A shooter at the origin attacking a round target of team 1 at `at`, and the target,
    /// once its missile flies, in tick 2.
    fn launch(self, game: &mut Match, at: impl Into<Vec3>) -> StableId {
        self.launch_at(game, self.round, at)
    }

    /// A shooter at the origin attacking a target of `unit_type` and team 1 at `at`, and the
    /// target, once its missile flies, in tick 2.
    fn launch_at(self, game: &mut Match, unit_type: UnitType, at: impl Into<Vec3>) -> StableId {
        let shooter = Spawn::of(self.shooter, (0, 0, 0)).place(game);
        let target = Spawn::of(unit_type, at).team(Team::new(1)).place(game);
        Combat::attack(game, shooter, target);
        let mut ticks = 0;
        while Projectiles::projectiles(game).is_empty() {
            game.step();
            ticks += 1;
            assert!(ticks < 20, "no missile launched");
        }
        target
    }
}

/// The steered state of the one projectile of `game`: the meters it flew, the ticks it flew, its
/// speed a tick, its heading, and whether it lost its target; it falls in none of the tests that
/// read it.
fn state(game: &mut Match) -> (Num, u32, Num, Vec3, bool) {
    let FlightState::Steered(SteeredState {
        flown,
        steps,
        motion: SteeredMotion::Speed(speed),
        heading,
        lost,
        fell_from: None,
    }) = *game.query::<&FlightState>().single(game).unwrap()
    else {
        panic!("a steered flight's state");
    };
    (flown.get(), steps, speed, heading.get(), lost)
}

/// Whether the restore check holds each state `states` makes of the steered state of the one
/// projectile of `game`, on that projectile.
fn checks<const N: usize>(
    game: &mut Match,
    states: impl FnOnce(SteeredState) -> [FlightState; N],
) -> [bool; N] {
    let (entity, &state) = game.query::<(Entity, &FlightState)>().single(game).unwrap();
    let FlightState::Steered(steered) = state else {
        panic!("a steered flight's state");
    };
    states(steered).map(|state| state.check(game, entity))
}

/// Where the one projectile of `game` stands, none when it ended.
fn standing(game: &Match) -> Option<Vec3> {
    let projectiles = Projectiles::projectiles(game);
    assert!(projectiles.len() <= 1, "one projectile");
    projectiles.first().copied()
}

/// Whether `got` lies within `bits` of 2⁻²⁴ of `want`'s decimals on each axis.
fn near(got: Vec3, want: [&str; 3], bits: i64) -> bool {
    [got.x, got.y, got.z]
        .into_iter()
        .zip(want.map(|text| text.parse::<Num>().unwrap()))
        .all(|(got, want)| (got - want).to_bits().abs() <= bits)
}

#[test]
fn a_steered_missile_speeds_up_from_its_launch_and_strikes_its_target() {
    // It leaves at 15 m/s, half a meter a tick, and gains 225 m/s², 225 / 30² = ¼ m a tick each
    // tick, up to 1 m a tick: its steps are ¾ and then 1 m, along x toward the target at
    // (10, 0, 0), standing at ¾, 1¾, …, 9¾, where its point lies within the target's body of
    // 1 m, which takes its 30.
    let data = missile(
        steer(1350)
            .launch_speed(Num::int(15))
            .acceleration(Num::int(225))
            .build()
            .unwrap(),
    );
    let mut game = volley_match();
    let target = Steering::place(&mut game, &data).launch(&mut game, (10, 0, 0));
    let along = |x: Num| Vec3::new(x, Num::ZERO, Num::ZERO);
    let flying = |flown: Num, steps, speed| (flown, steps, speed, along(Num::ONE), false);
    assert_eq!(standing(&game), Some(Vec3::ZERO));
    assert_eq!(state(&mut game), flying(Num::ZERO, 0, Num::HALF));
    let three_quarters = Num::QUARTER * 3;
    game.step();
    assert_eq!(standing(&game), Some(along(three_quarters)));
    assert_eq!(state(&mut game), flying(three_quarters, 1, three_quarters));
    game.step();
    let seven_quarters = three_quarters + Num::ONE;
    assert_eq!(standing(&game), Some(along(seven_quarters)));
    assert_eq!(state(&mut game), flying(seven_quarters, 2, Num::ONE));
    // A restored state is its flight's: a steered one of a speed from 0 to its type's 1 m a
    // tick, which may have lost the unit it tracks, and of no other kind.
    assert_eq!(
        checks(&mut game, |state| [
            FlightState::Steered(state),
            FlightState::Steered(SteeredState {
                motion: SteeredMotion::Speed(Num::ZERO),
                lost: true,
                ..state
            }),
            FlightState::Steered(SteeredState {
                motion: SteeredMotion::Speed(Num::ONE + Num::EPSILON),
                ..state
            }),
            FlightState::Steered(SteeredState {
                motion: SteeredMotion::Speed(-Num::EPSILON),
                ..state
            }),
            FlightState::Homing(HomingState::default()),
            FlightState::Line(LineState::default()),
        ]),
        [true, true, false, false, false, false]
    );
    game.steps(7);
    assert_eq!(standing(&game), Some(along(seven_quarters + Num::int(7))));
    assert_eq!(Stats::health(&game, target), 100);
    game.step();
    assert_eq!(standing(&game), None);
    assert_eq!(Stats::health(&game, target), 70);
}

#[test]
fn a_missile_coasts_inert_until_its_ignition_and_falls_by_its_gravity_as_its_fuel_runs_out() {
    // Of no turn, at a target of no height at (8, 3, 0), raised by twice its climb of 3 over its
    // distance of 8 to (1, ¾, 0), its heading is (0.8, 0.6, 0). It leaves at 15 m/s, ½ m a tick,
    // and coasts at it for 100 ms, 3 ticks, to 1½ m along its heading, (1.2, 0.9, 0), striking
    // nothing on its way: an enemy 2 m tall at (0.6, 0, 0) stands round its second and third
    // points. Then it gains ¼ m a tick each tick up to 1 m, ¾, 1 and 1 m in the 3 ticks
    // of its fuel of 100 ms, to 4¼ m along, (3.4, 2.55, 0). Then it falls by 450 m/s², half of
    // which a tick squared is ¼ m: k ticks into its fall it stands at
    // (3.4 + 0.8k, 2.55 + 0.6k − ¼k², 0), at (4.2, 2.9), (5, 2.75), (5.8, 2.1), and in its fourth
    // tick its point, (6.6, 0.95, 0), meets an enemy 2 m tall at (6.6, 0, 0), which takes its 30.
    let steer = |fuel: Fuel| {
        let steer = SteerData::builder(SteerTurn::Rate(Num::ZERO))
            .launch_speed(Num::int(15))
            .acceleration(Num::int(225))
            .ignition_ms(100);
        let steer = match fuel {
            Fuel::Falls => steer.fuel_ms(100).fall_gravity(Num::int(450)),
            Fuel::Ends => steer.fuel_ms(100),
            Fuel::None => steer,
        };
        missile(steer.build().unwrap())
    };
    let flight = |fuel: Fuel| {
        let data = steer(fuel);
        let mut game = volley_match();
        let steering = Steering::place(&mut game, &data);
        let enemies = ["0.6", "6.6"].map(|x| {
            let at = Vec3::new(x.parse().unwrap(), Num::ZERO, Num::ZERO);
            Spawn::of(steering.tall, at)
                .team(Team::new(1))
                .place(&mut game)
        });
        steering.launch(&mut game, (8, 3, 0));
        (game, enemies)
    };
    let (mut game, enemies) = flight(Fuel::Falls);
    let flown = [
        ["0.4", "0.3", "0"],
        ["0.8", "0.6", "0"],
        ["1.2", "0.9", "0"],
        ["1.8", "1.35", "0"],
        ["2.6", "1.95", "0"],
        ["3.4", "2.55", "0"],
    ];
    for want in flown {
        game.step();
        let at = standing(&game).unwrap();
        assert!(near(at, want, 64), "{at:?} for {want:?}");
    }
    // A restored state of a steer that falls may hold where its fall started, within the bound.
    assert_eq!(
        checks(&mut game, |state| [
            FlightState::Steered(SteeredState {
                fell_from: Some(Vec3::from((1, 2, 0))),
                ..state
            }),
            FlightState::Steered(SteeredState {
                fell_from: Some(Vec3::new(Num::ZERO, Num::ZERO, Num::MAX)),
                ..state
            }),
        ]),
        [true, false]
    );
    for want in [["4.2", "2.9", "0"], ["5", "2.75", "0"], ["5.8", "2.1", "0"]] {
        game.step();
        let at = standing(&game).unwrap();
        assert!(near(at, want, 64), "{at:?} for {want:?}");
    }
    game.step();
    assert_eq!(standing(&game), None);
    assert_eq!(enemies.map(|id| Stats::health(&game, id)), [100, 70]);

    // With no fall, it ends where it stands as its fuel runs out, at (3.4, 2.55, 0), striking
    // nothing; and a restored state of its holds no fall.
    let (mut game, enemies) = flight(Fuel::Ends);
    game.steps(6);
    assert!(standing(&game).is_some());
    assert_eq!(
        checks(&mut game, |state| [FlightState::Steered(SteeredState {
            fell_from: Some(Vec3::from((1, 2, 0))),
            ..state
        })]),
        [false]
    );
    game.step();
    assert_eq!(standing(&game), None);
    assert_eq!(enemies.map(|id| Stats::health(&game, id)), [100, 100]);

    // With no fuel, it flies on past where its fuel would run out, 1 m a tick toward its point,
    // to (4.2, 3.15, 0) one tick on, as Zero Hour's missile of a `FuelLifetime` of 0 does.
    let (mut game, _) = flight(Fuel::None);
    game.steps(7);
    let at = standing(&game).unwrap();
    assert!(near(at, ["4.2", "3.15", "0"], 64), "{at:?}");
}

/// The velocity and the heading of the one projectile of `game`, of a steer that thrusts.
fn thrusting(game: &mut Match) -> (Vec3, Vec3) {
    let FlightState::Steered(SteeredState {
        motion: SteeredMotion::Velocity(velocity),
        heading,
        ..
    }) = *game.query::<&FlightState>().single(game).unwrap()
    else {
        panic!("a thrusting flight's state");
    };
    (velocity, heading.get())
}

#[test]
fn a_thrusting_missile_flies_by_its_thrust_its_damping_and_its_gravity() {
    // At 30 m/s, 1 m a tick, gaining 450 m/s², ½ m a tick squared, its damping is ½ a tick,
    // 450 ÷ (30 × 30), so from its launch of ½ m a tick along x at (10, 0, 0) its velocity is
    // v + ½ − ½v: ¾, ⅞, 15/16, toward its speed, at ¾, 1⅝, 2 9/16, where a missile of no thrust
    // steps ½ + ½ = 1 m a tick from its first, to 2.
    let along = |x: Num| Vec3::new(x, Num::ZERO, Num::ZERO);
    let thrust = |angle: i64, gravity: i64| {
        let thrust = ThrustData::new(Num::int(angle), Num::int(gravity), Num::ZERO);
        SteerData::builder(SteerTurn::Thrust(thrust))
            .fuel_ms(10_000)
            .launch_speed(Num::int(15))
    };
    let launched = |steer: SteerDataBuilder, at: (i32, i32, i32)| {
        let data = missile(steer.acceleration(Num::int(450)).build().unwrap());
        let mut game = volley_match();
        Steering::place(&mut game, &data).launch(&mut game, at);
        game
    };
    let mut game = launched(thrust(30, 0), (10, 0, 0));
    assert_eq!(thrusting(&mut game), (along(Num::HALF), along(Num::ONE)));
    let eighths = |n: i64| Num::int(n) / 8;
    let sixteenths = |n: i64| Num::int(n) / 16;
    for (at, velocity) in [
        (eighths(6), eighths(6)),
        (eighths(13), eighths(7)),
        (sixteenths(41), sixteenths(15)),
    ] {
        game.step();
        assert_eq!(standing(&game), Some(along(at)));
        assert_eq!(thrusting(&mut game), (along(velocity), along(Num::ONE)));
    }
    let mut game = launched(steer(0).launch_speed(Num::int(15)), (10, 0, 0));
    game.steps(2);
    assert_eq!(standing(&game), Some(along(Num::int(2))));
    // A restored state moves by a velocity within the world's bound when its steer thrusts, and
    // by a speed when it does not.
    let mut game = launched(thrust(30, 0), (10, 0, 0));
    assert_eq!(
        checks(&mut game, |state| [
            FlightState::Steered(state),
            FlightState::Steered(SteeredState {
                motion: SteeredMotion::Velocity(Vec3::new(Num::ZERO, Num::ZERO, Num::MAX)),
                ..state
            }),
            FlightState::Steered(SteeredState {
                motion: SteeredMotion::Speed(Num::HALF),
                ..state
            }),
        ]),
        [true, false, false]
    );
    let mut game = launched(steer(0).launch_speed(Num::int(15)), (10, 0, 0));
    assert_eq!(
        checks(&mut game, |state| [FlightState::Steered(SteeredState {
            motion: SteeredMotion::Velocity(along(Num::HALF)),
            ..state
        })]),
        [false]
    );

    // Within its lock it steps straight at its target at its velocity's length, at least its lock
    // speed: from rest, of a lock of 20 m and a lock speed of 15 m/s, ½ m a tick, to ½ and 1, and
    // its velocity is its step; of none, it stands.
    let locked = |lock_speed: i64| {
        let thrust = ThrustData::new(Num::int(30), Num::ZERO, Num::int(lock_speed));
        let steer = SteerData::builder(SteerTurn::Thrust(thrust))
            .fuel_ms(10_000)
            .lock(Num::int(20))
            .launch_speed(Num::ZERO);
        let mut game = launched(steer, (10, 0, 0));
        game.steps(2);
        let stands = standing(&game);
        (stands, thrusting(&mut game).0)
    };
    assert_eq!(locked(15), (Some(along(Num::ONE)), along(Num::HALF)));
    assert_eq!(locked(0), (Some(Vec3::ZERO), Vec3::ZERO));

    // At (8, 3, 0) it leaves along (0.8, 0.6, 0), v₀ = (0.4, 0.3, 0), and its gravity of 225 m/s²
    // pulls ¼ m a tick squared. Thrusting along its heading alone, of an angle of 0, its heading
    // turning along its velocity, its velocity is v + ½h − ½v − (0, ¼, 0):
    // (0.6, 0.2, 0), then (0.7, 0.15, 0) as its heading turns to v₁'s (0.9486833, 0.3162278, 0),
    // then (0.8243416, −0.0168861, 0) by that heading, at (0.6, 0.2), (1.3, 0.35) and
    // (2.1243416, 0.3331139).
    let mut game = launched(thrust(0, 225), (8, 3, 0));
    for (at, velocity) in [
        (["0.6", "0.2", "0"], ["0.6", "0.2", "0"]),
        (["1.3", "0.35", "0"], ["0.7", "0.15", "0"]),
        (
            ["2.1243416", "0.3331139", "0"],
            ["0.8243416", "-0.0168861", "0"],
        ),
    ] {
        game.step();
        let stands = standing(&game).unwrap();
        assert!(near(stands, at, 64), "{stands:?} for {at:?}");
        let (got, _) = thrusting(&mut game);
        assert!(near(got, velocity, 64), "{got:?} for {velocity:?}");
    }
    let (_, heading) = thrusting(&mut game);
    assert!(
        near(heading, ["0.9778024", "0.2095291", "0"], 64),
        "{heading:?}"
    );
    // Within a straight run it thrusts along its heading, which keeps its launch's: (0.6, 0.2, 0),
    // (0.7, 0.15, 0) as above, then (0.75, 0.125, 0), at (2.05, 0.475).
    let mut game = launched(thrust(180, 225).straight(Num::int(100)), (8, 3, 0));
    game.steps(3);
    let stands = standing(&game).unwrap();
    assert!(near(stands, ["2.05", "0.475", "0"], 64), "{stands:?}");
    let (velocity, heading) = thrusting(&mut game);
    assert!(near(velocity, ["0.75", "0.125", "0"], 64), "{velocity:?}");
    assert!(near(heading, ["0.8", "0.6", "0"], 64), "{heading:?}");
    // Thrusting every way, at 180°, it thrusts along û(|w| + ½) − w, where û
    // is the way to its target and w its velocity less its next tick's gravity, as
    // `calcDirectionToApplyThrust` solves it: first from w = (0.4, 0.05, 0) along
    // (0.8577157, 0.5141242, 0), to v₁ = (0.6288579, 0.1570621, 0), then on to (1.2690300,
    // 0.3649233) and (1.9281670, 0.5863379), its heading along v₂, (0.9511191, 0.3088244, 0).
    let mut game = launched(thrust(180, 225), (8, 3, 0));
    for at in [
        ["0.6288579", "0.1570621", "0"],
        ["1.2690300", "0.3649233", "0"],
        ["1.9281670", "0.5863379", "0"],
    ] {
        game.step();
        let stands = standing(&game).unwrap();
        assert!(near(stands, at, 64), "{stands:?} for {at:?}");
    }
    let (_, heading) = thrusting(&mut game);
    assert!(
        near(heading, ["0.9511191", "0.3088244", "0"], 64),
        "{heading:?}"
    );
}

/// The fuel of the missile of a test of its fuel: one that falls as it runs out, one that ends
/// there, or none.
#[derive(Debug, Clone, Copy)]
enum Fuel {
    Falls,
    Ends,
    None,
}

#[test]
fn a_steered_missile_turns_by_at_most_its_bound_after_its_straight_run() {
    // Launched along x at a target at (10, 0, 0), which moves to (1, 0, 10): in its straight run
    // of 1 m its first step keeps x, to (1, 0, 0). Its next turns a quarter turn, to z: whole at
    // 90° a tick, 2,700 °/s, to (1, 0, 1), then on to (1, 0, 9), where its point meets the
    // target's body; at 45° a tick only to (cos 45°, 0, sin 45°), (1 + √½, 0, √½).
    let flight = |turn_rate| {
        let data = missile(steer(turn_rate).straight(Num::ONE).build().unwrap());
        let mut game = volley_match();
        let target = Steering::place(&mut game, &data).launch(&mut game, (10, 0, 0));
        put(&mut game, target, Vec3::from((1, 0, 10)));
        game.step();
        assert_eq!(standing(&game), Some(Vec3::from((1, 0, 0))));
        game.step();
        (game, target)
    };
    let (mut game, target) = flight(2700);
    assert_eq!(standing(&game), Some(Vec3::from((1, 0, 1))));
    game.steps(7);
    assert_eq!(standing(&game), Some(Vec3::from((1, 0, 8))));
    game.step();
    assert_eq!(standing(&game), None);
    assert_eq!(Stats::health(&game, target), 70);
    let (game, _) = flight(1350);
    let half = "0.7071067812";
    assert!(near(
        standing(&game).unwrap(),
        ["1.7071067812", "0", half],
        4
    ));
}

#[test]
fn a_lock_flies_straight_onto_its_target_where_a_steer_of_no_turn_flies_by() {
    // Launched along x at a target at (10, 0, 0), which moves to (0, 0, 3), with no turn: within
    // a lock of 10 m it steps straight at the target's center, to (0, 0, 1) and (0, 0, 2), where
    // its point meets the target's body; with no lock it flies on along x, and ends as its fuel
    // of 100 ms, 3 ticks, runs out, standing at (3, 0, 0), striking nothing.
    let flight = |lock: i64| {
        let data = missile(
            SteerData::builder(SteerTurn::Rate(Num::ZERO))
                .fuel_ms(100)
                .lock(Num::int(lock))
                .build()
                .unwrap(),
        );
        let mut game = volley_match();
        let target = Steering::place(&mut game, &data).launch(&mut game, (10, 0, 0));
        put(&mut game, target, Vec3::from((0, 0, 3)));
        (game, target)
    };
    let (mut game, target) = flight(10);
    game.step();
    assert_eq!(standing(&game), Some(Vec3::from((0, 0, 1))));
    game.step();
    assert_eq!(standing(&game), None);
    assert_eq!(Stats::health(&game, target), 70);
    let (mut game, target) = flight(0);
    for x in 1..=3 {
        game.step();
        assert_eq!(standing(&game), Some(Vec3::from((x, 0, 0))));
    }
    game.step();
    assert_eq!(standing(&game), None);
    assert_eq!(Stats::health(&game, target), 100);
}

#[test]
fn a_steered_missile_strikes_a_unit_on_its_way_and_ends_as_its_target_dies() {
    // Along x at a target at (10, 0, 0): an enemy of a body of 1 m at (5, 0, 0) stands on its way,
    // and its point meets that enemy's body at 4 m, in its fourth step, which takes the 30.
    let data = missile(steer(1350).build().unwrap());
    let mut game = volley_match();
    let steering = Steering::place(&mut game, &data);
    let between = Spawn::of(steering.round, (5, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    let target = steering.launch(&mut game, (10, 0, 0));
    game.steps(3);
    assert_eq!(standing(&game), Some(Vec3::from((3, 0, 0))));
    game.step();
    assert_eq!(standing(&game), None);
    assert_eq!(
        [between, target].map(|id| Stats::health(&game, id)),
        [70, 100]
    );

    // A target that dies ends it in its next step, striking nothing.
    let mut game = volley_match();
    let target = Steering::place(&mut game, &data).launch(&mut game, (10, 0, 0));
    game.step();
    let entity = game.unit_entity(target);
    game.entity_mut(entity).insert(Dead);
    game.step();
    assert_eq!(standing(&game), None);
    assert_eq!(Stats::health(&game, target), 100);
}

#[test]
fn a_cruising_missile_holds_its_height_until_its_dive_and_one_ends_on_the_ground() {
    // Turning any way, 5,400 °/s or half a turn a tick, at a target 2 m tall at (10, 0, 0),
    // cruising 3 m up until within 4 m of it on the ground: it steers at (10, 3, 0), its step
    // (10, 3, 0) / √109 from the origin, to (0.957826, 0.287348, 0), and stays up; from x = 6 on,
    // within its dive, it steers at the target's center, (10, 1, 0), and strikes it.
    let data = missile(
        steer(5400)
            .cruise(CruiseData::new(Num::int(3), Num::int(4)))
            .build()
            .unwrap(),
    );
    let mut game = volley_match();
    let steering = Steering::place(&mut game, &data);
    let target = steering.launch_at(&mut game, steering.tall, (10, 0, 0));
    game.step();
    assert!(near(
        standing(&game).unwrap(),
        ["0.9578262852", "0.2873478856", "0"],
        4
    ));
    while standing(&game).is_some_and(|at| at.x < Num::int(6)) {
        assert!(standing(&game).unwrap().y > Num::ZERO);
        game.step();
    }
    while standing(&game).is_some() {
        game.step();
    }
    assert_eq!(Stats::health(&game, target), 70);

    // At a target 2 m below the ground at (8, 0, 0), turning any way: its first step, toward the
    // target's center, (8, −2, 0) / √68, passes under the ground, where it ends, striking
    // nothing.
    let data = missile(steer(5400).build().unwrap());
    let mut game = volley_match();
    let target = Steering::place(&mut game, &data).launch(&mut game, (8, -2, 0));
    game.step();
    assert_eq!(standing(&game), None);
    assert_eq!(Stats::health(&game, target), 100);
}

#[test]
fn a_steered_missile_that_falls_through_a_deck_ends_on_it_unless_it_coasts() {
    // From (0, 4, 0) at a target at (8, 0, 0), over a deck that rises a meter a meter, at 1.5 + x
    // m. Turning at once, it falls along (2, −1, 0) / √5, at 4 − x / 2 m, so it meets the deck at
    // x = 5 / 3, in its second step, and ends there; coasting its first 4 ticks, it flies level,
    // inert, under the deck past x = 2.5 to (3, 4, 0) in its third.
    for (ignition_ms, ends) in [(0, true), (133, false)] {
        let data = missile(steer(5400).ignition_ms(ignition_ms).build().unwrap());
        let mut game = volley_match();
        let core = UnitTypeCore::default();
        let shell = Units::load_type(&mut game, TypeScope::Mode, "missile", &core);
        Projectiles::load_type(&mut game, shell, &data);
        let unit = target().load(&mut game);
        let source = Spawn::of(unit, (0, 0, 9)).place(&mut game);
        let aimed = Spawn::of(unit, (8, 0, 0)).team(Team::new(1));
        let aimed = aimed.place(&mut game);
        let [from, to] = [0, 10].map(|x| [Num::int(x), Num::ZERO]);
        let heights = [Num::int(3) / 2, Num::int(23) / 2];
        let deck = Deck::new(from, to, Num::int(4), heights).unwrap();
        game.insert_resource(MatchDecks::of_map(&[deck]));
        Projectiles::fire_aimed(&mut game, source, shell, Vec3::from((0, 4, 0)), aimed);
        game.steps(2);
        assert!(standing(&game).is_some());
        game.step();
        assert_eq!(standing(&game).is_none(), ends);
        game.step();
        let coasted = (!ends).then_some(Vec3::from((3, 4, 0)));
        assert_eq!(standing(&game), coasted);
        assert_eq!(Stats::health(&game, aimed), 100);
    }
}

#[test]
fn a_flight_to_a_point_locks_on_within_its_points_lock_its_units_lock_by_default() {
    // Tracking no target, turning any way, at a target at (4, 0, 0), cruising 3 m up with no dive:
    // within a point's lock of 10 m, its own or its lock's, it steps straight at the point, to
    // (1, 0, 0); within a point's lock of 0 it steers at (4, 3, 0), its step (4, 3, 0) / 5, to
    // (0.8, 0.6, 0), however wide its lock at a unit.
    let first = |lock: SteerDataBuilder| {
        let cruise = CruiseData::new(Num::int(3), Num::ZERO);
        let data = missile(lock.cruise(cruise).tracks(false).build().unwrap());
        let mut game = volley_match();
        Steering::place(&mut game, &data).launch(&mut game, (4, 0, 0));
        game.step();
        standing(&game).unwrap()
    };
    let ten = Num::int(10);
    assert_eq!(first(steer(5400).point_lock(ten)), Vec3::from((1, 0, 0)));
    assert_eq!(first(steer(5400).lock(ten)), Vec3::from((1, 0, 0)));
    let unlocked = first(steer(5400).lock(ten).point_lock(Num::ZERO));
    assert!(near(unlocked, ["0.8", "0.6", "0"], 4), "{unlocked:?}");
}

#[test]
fn a_missile_that_tracks_no_target_flies_to_where_it_stood_and_ends_there() {
    // Tracking no target, at a target at (4, 0, 0) that moves to (0, 0, 4): it flies on to
    // (4, 0, 0), a meter a tick, and ends there, its target struck by nothing.
    let data = missile(steer(1350).tracks(false).build().unwrap());
    let mut game = volley_match();
    let target = Steering::place(&mut game, &data).launch(&mut game, (4, 0, 0));
    put(&mut game, target, Vec3::from((0, 0, 4)));
    // It tracks no unit, so a restored state that lost one is none of its.
    assert_eq!(
        checks(&mut game, |state| [
            FlightState::Steered(state),
            FlightState::Steered(SteeredState {
                lost: true,
                ..state
            }),
        ]),
        [true, false]
    );
    for x in 1..4 {
        game.step();
        assert_eq!(standing(&game), Some(Vec3::from((x, 0, 0))));
    }
    game.step();
    assert_eq!(standing(&game), None);
    assert_eq!(Stats::health(&game, target), 100);

    // One that hits nothing on its way meets the target it aimed at all the same: at a target of
    // a body of 1 m that stands at (4, 0, 0), its point meets the body at 3 m, in its third step,
    // which takes the 30 (04-capabilities/actions.md, A steered flight meets the units on its
    // way).
    let data = missile(steer(1350).tracks(false).build().unwrap()).hitting(ProjectileHits::Nothing);
    let mut game = volley_match();
    let target = Steering::place(&mut game, &data).launch(&mut game, (4, 0, 0));
    game.steps(2);
    assert_eq!(standing(&game), Some(Vec3::from((2, 0, 0))));
    game.step();
    assert_eq!(standing(&game), None);
    assert_eq!(Stats::health(&game, target), 70);
}

#[test]
fn a_steered_missile_leaves_its_next_barrel_as_its_turret_pitches_and_turns_it() {
    // A shooter facing 0° at the origin, of a turret turning 6° a tick about (1, 0, 0) and
    // pitching 30° a tick to its fire pitch of 45° about (0, 2, 0), at a target 10 m along −z, 90°
    // round. Its first barrel, at (1, 2, 0) along `x`, pitched 45° about its pivot: (c, 2 + s, 0),
    // c = s = √½; turned 90° about the turret's: (c − 1, 2 + s, 0) to (0, 2 + s, 1 − c), so
    // (1, 2 + s, 1 − c) = (1, 2.7071068, 0.2928932), along (0, s, −c), up and toward the target,
    // which lies below it, so no climb raises it. The second barrel, (1, 2, 1), leaves 1 m along
    // `x` from the first after the turn, at (2, 2.7071068, 0.2928932), with the next shot.
    let data = missile(steer(1350).straight(Num::int(100)).build().unwrap());
    let mut game = volley_match();
    let missile_type = Units::load_type(
        &mut game,
        TypeScope::Mode,
        "missile",
        &UnitTypeCore::default(),
    );
    Projectiles::load_type(&mut game, missile_type, &data);
    let shooter = Armed::melee(Num::int(100), Num::int(20), 2, 4, Num::int(30))
        .ranged(missile_type)
        .on_death(OnDeath::Stay)
        .load(&mut game);
    let rate = *game.resource::<MatchRate>();
    let pitch = TurretPitchData::new(Num::int(900), Some(Num::int(45)), Num::ZERO, Num::ZERO)
        .unwrap()
        .about(UnitOffset::new([0, 2, 0].map(Num::int)).unwrap());
    let turret = TurretData::new(
        Num::int(180),
        Num::int(2),
        DeclaredName::new("weapon").unwrap(),
    )
    .unwrap()
    .about(UnitOffset::new([1, 0, 0].map(Num::int)).unwrap())
    .pitched(pitch);
    Units::give_type(
        &mut game,
        shooter,
        Turret::of(&turret, SlotKind::new(0), rate),
    );
    let slots = game
        .resource::<ById<UnitType, ActionSlots>>()
        .get(shooter)
        .unwrap();
    let weapon = slots.slot(0).unwrap().action.unwrap();
    let barrel = |x: i32, y: i32, z: i32| [Vec3::from((x, y, z)), Vec3::from((1, 0, 0))];
    let barrels = Barrels::of_weapon(weapon, &[barrel(1, 2, 0), barrel(1, 2, 1)]);
    Units::give_type(&mut game, shooter, barrels);
    let round = target().load(&mut game);
    let shooter = Spawn::of(shooter, (0, 0, 0)).place(&mut game);
    let target = Spawn::of(round, (0, 0, -10))
        .team(Team::new(1))
        .place(&mut game);
    Combat::attack(&mut game, shooter, target);
    let launched = |game: &mut Match, count: usize| {
        let mut ticks = 0;
        while Projectiles::projectiles(game).len() < count {
            game.step();
            ticks += 1;
            assert!(ticks < 30, "no missile launched");
        }
        *Projectiles::projectiles(game).last().unwrap()
    };
    // Each coordinate within 2⁻²⁰ of its decimals, past the rounding of the two turns' sines.
    let first = launched(&mut game, 1);
    assert!(
        near(first, ["1", "2.7071068", "0.2928932"], 1 << 4),
        "{first:?}"
    );
    let heading = state(&mut game).3;
    assert!(
        near(heading, ["0", "0.7071068", "-0.7071068"], 1 << 4),
        "{heading:?}"
    );
    let second = launched(&mut game, 2);
    assert!(
        near(second, ["2", "2.7071068", "0.2928932"], 1 << 4),
        "{second:?}"
    );
}
