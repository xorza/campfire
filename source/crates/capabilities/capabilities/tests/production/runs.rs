use std::num::NonZeroI64;

use bevy_ecs::query::{With, Without};
use campfire_abilities::{Abilities, CastData};
use campfire_actions::{ActionData, ActionTarget, EffectTo, SpawnEffectData, Targeting};
use campfire_actions::{ActionRange, AttackAim};
use campfire_airfields::{
    DiveData, DropActionData, DropsData, FormationData, OrbitData, OrbitFireData, Run, RunEdge,
    RunEffectData, RunEnd, RunOpenData, SecondData, StrafeData,
};
use campfire_combat::internals::TestWeapon;
use campfire_combat::{Combat, Rate, WeaponDamage};
use campfire_geometry::{Bounds, Polygon};
use campfire_math::SinCos;
use campfire_names::{Filter, MatchNames};
use campfire_navigation::{FlightData, FlightRise, Navigation, Walker, WingsData};
use campfire_orders::{OrderDropCause, OrdersDirective};
use campfire_projectiles::{
    FreeFallData, ProjectileData, ProjectileDeliveryData, ProjectileFlightData, ProjectileHits,
    Projectiles,
};
use campfire_script::ScriptLimits;
use campfire_sim::{MatchRate, Position};
use campfire_units::{
    Deaths, Facing, FliesOff, GroundPoint, Life, MapBook, PlayArea, Surfaces, Wall,
};
use campfire_values::{RelationSet, Scalar};

use super::*;
use crate::abilities::effect;

/// Square bounds of `half` meters each way from the origin.
const fn square(half: i64) -> Bounds {
    Bounds::new([Num::int(-half); 2], [Num::int(half); 2]).unwrap()
}

/// The living aircraft of runs, by stable id: each one's place and the degrees it faces.
fn aircraft(game: &mut Match) -> Vec<(Vec3, Num)> {
    let mut units =
        game.query_filtered::<(&StableId, &Position, &Facing), (With<Run>, Without<Dead>)>();
    let mut found: Vec<_> = units
        .iter(game)
        .map(|(&id, position, facing)| (id, position.get(), facing.degrees()))
        .collect();
    found.sort_unstable_by_key(|&(id, ..)| id);
    found
        .into_iter()
        .map(|(_, at, degrees)| (at, degrees))
        .collect()
}

/// A run of 3 hawks 46 m back, 10 m apart, converging by `converge`, of `drops`.
fn hawks(converge: Num, drops: Option<DropsData>) -> RunEffectData {
    RunEffectData {
        unit_type: DeclaredName::new("hawk").unwrap(),
        edge: RunEdge::NearSource,
        lead: Num::int(46),
        formation: FormationData {
            count: NonZeroU8::new(3).unwrap(),
            spacing: Num::int(10),
            converge,
            scatter: Num::ZERO,
        },
        drops,
        dive: None,
        orbit: None,
        delay_ms_max: None,
        open: None,
    }
}

/// The point the runs' casts aim at, unless a test says otherwise.
const AIM: RunAim = RunAim::Point((0, 0, -20));

/// What a run's cast aims at: a point, or a unit placed there.
#[derive(Debug, Clone, Copy)]
enum RunAim {
    Point((i32, i32, i32)),
    Unit((i32, i32, i32)),
}

/// A match of bounds 100 m and a play area 50 m each way from the origin, whose caster at
/// (0, 0, 40) casts `run` at `aim`, its point or a unit there, as it returns; hawks step 4 m a
/// tick at 8 m on wings, a bomb, a drop, spawns a crater where it is cast, and a falling bomb, a
/// drop, delivers a shell that falls a meter a tick, of no hit, which spawns a crater where it
/// ends.
fn cast_run(run: RunEffectData, aim: RunAim) -> Match {
    cast_armed_run(run, aim, &RUNS, |_| {})
}

/// The capabilities of a run's match.
const RUNS: [Capability; 7] = [
    Capability::Stats,
    Capability::Combat,
    Capability::Abilities,
    Capability::Production,
    Capability::Navigation,
    Capability::Projectiles,
    Capability::Airfields,
];

/// The match of `cast_run`, of `declared`, `arm` run on it before its first tick, as a weapon
/// loads.
fn cast_armed_run(
    run: RunEffectData,
    aim: RunAim,
    declared: &[Capability],
    arm: impl FnOnce(&mut Match),
) -> Match {
    let mut game = Abilities::match_of(ScriptLimits::ROOMY, declared);
    MapBook::amend(&mut game, |_, map| {
        map.bounds = square(100);
        map.play = square(50);
    });
    PlayArea::set(&mut game, square(50));
    let hawk = Units::load_type(&mut game, TypeScope::Mode, "hawk", &UnitTypeCore::default());
    Units::give_type(&mut game, hawk, MoveStep::new(Num::int(4)).unwrap());
    let hz = Num::int(NonZeroI64::from(game.resource::<MatchRate>().hz()).get());
    let wings = WingsData::new(hz, Num::int(10)).unwrap();
    let flight = FlightData::new(Num::int(8), FlightRise::Climb(hz), Num::int(3)).unwrap();
    Navigation::load_flight(&mut game, hawk, flight.winged(wings));
    Units::load_type(
        &mut game,
        TypeScope::Mode,
        "crater",
        &UnitTypeCore::default(),
    );
    let crater = SpawnEffectData {
        count: None,
        scatter: None,
        unit_type: DeclaredName::new("crater").unwrap(),
        team: None,
        duration_ms: None,
        duration_ms_max: None,
        dies: false,
        stick: None,
        tethered: None,
        border: None,
        clear: None,
        inherits: None,
        inside: None,
        open_within: None,
        turned: false,
    };
    let bomb = ActionData {
        section: Box::new(DropActionData::default()),
        on_resolve: vec![effect(Box::new(crater.clone()), EffectTo::Reached)],
        ..ActionData::of(Targeting::Point, CastData::default())
    };
    Abilities::load_weapon(&mut game, "bomb", &bomb);
    let shell = Units::load_type(
        &mut game,
        TypeScope::Mode,
        "shell",
        &UnitTypeCore::default(),
    );
    let falls = FreeFallData::new(Num::int(900), Num::ZERO).unwrap();
    let shell_data = ProjectileData::flying_as(Num::int(30), ProjectileFlightData::Fall(falls));
    Projectiles::load_type(
        &mut game,
        shell,
        &shell_data.hitting(ProjectileHits::Nothing),
    );
    let falling = ActionData {
        section: Box::new(DropActionData::default()),
        delivery: Some(Box::new(ProjectileDeliveryData::one(
            DeclaredName::new("shell").unwrap(),
        ))),
        on_end: vec![effect(Box::new(crater), EffectTo::Reached)],
        ..ActionData::of(Targeting::Point, CastData::default())
    };
    Abilities::load_weapon(&mut game, "falling_bomb", &falling);
    let targeting = match aim {
        RunAim::Point(_) => Targeting::Point,
        RunAim::Unit(_) => Targeting::Unit(vec![FilterData::all()]),
    };
    let data = ActionData {
        on_resolve: vec![effect(Box::new(run), EffectTo::Reached)],
        ..ActionData::of(targeting, CastData::default())
    };
    let strike = Abilities::load_weapon(&mut game, "strike", &data);
    let caster = Spawn::named(&game, "caster", (0, 0, 40))
        .parts(Abilities::caster_parts(strike, 1))
        .place(&mut game);
    let target = match aim {
        RunAim::Point(at) => ActionTarget::Point(Vec3::from(at)),
        RunAim::Unit(at) => ActionTarget::Unit(Spawn::named(&game, "caster", at).place(&mut game)),
    };
    arm(&mut game);
    game.step();
    Abilities::cast(&mut game, caster, target);
    game
}

/// The craters, by stable id: each one's place on the ground plane.
fn craters(game: &mut Match) -> Vec<[Num; 2]> {
    let crater = game
        .resource::<MatchNames>()
        .named((TypeScope::Mode, "crater"));
    let crater: UnitType = crater.unwrap();
    let mut units = game.query::<(&StableId, &UnitType, &Position)>();
    let mut found: Vec<_> = units
        .iter(game)
        .filter(|&(_, &unit_type, _)| unit_type == crater)
        .map(|(&id, _, position)| (id, [position.get().x, position.get().z]))
        .collect();
    found.sort_unstable_by_key(|&(id, _)| id);
    found.into_iter().map(|(_, at)| at).collect()
}

/// An aircraft at `(x, 8, z)`, facing 90°.
const fn at(x: i64, z: i64) -> (Vec3, Num) {
    (
        Vec3::new(Num::int(x), Num::int(8), Num::int(z)),
        Num::int(90),
    )
}

#[test]
fn a_run_flies_in_from_the_edge_nearest_its_caster_in_its_v_and_leaves_past_the_bounds() {
    let mut game = cast_run(hawks(Num::ZERO, None), AIM);
    // From (0, 40) toward (0, −20), the run comes from the play area's most z, at (0, 50): the
    // lead 46 back at (0, 96), within the bounds, enters the tick after the cast, at its flight's
    // 8 m; each arm starts 6 past the bounds' most z, at (±10, 106), and enters 2 ticks later, at
    // (±10, 98), where its flight would be, as the lead has flown 2 steps of 4 m since. Each
    // flies 4 m in the tick it enters, on wings from its spawn at its height.
    assert_eq!(aircraft(&mut game), []);
    game.step();
    assert_eq!(aircraft(&mut game), [at(0, 92)]);
    game.step();
    assert_eq!(aircraft(&mut game), [at(0, 88)]);
    game.step();
    assert_eq!(aircraft(&mut game), [at(0, 84), at(10, 94), at(-10, 94)]);
    // The lead reaches the bounds' least z, −100, 46 ticks on, and leaves in the next, as its next
    // step would pass them; the arms, at −98 two ticks later, leave in the next; none dies.
    for _ in 0..46 {
        game.step();
    }
    assert_eq!(
        aircraft(&mut game),
        [at(0, -100), at(10, -90), at(-10, -90)]
    );
    game.step();
    assert_eq!(aircraft(&mut game), [at(10, -94), at(-10, -94)]);
    game.step();
    assert_eq!(aircraft(&mut game), [at(10, -98), at(-10, -98)]);
    game.step();
    assert_eq!(aircraft(&mut game), []);
    assert_eq!(game.resource::<Deaths>().iter().count(), 0);
    assert_eq!(Abilities::failed_calls(&mut game), []);
    // A run of the edge farthest from its target at (20, 0, −20), of more x and less z than the
    // play area's middle, enters at the corner of least x and most z, (−50, 50), whatever its
    // caster's place, and flies its 4 m toward the target along the diagonal in that tick,
    // 4 sin 45° along each axis.
    let far = RunEffectData {
        edge: RunEdge::FarFromTarget,
        lead: Num::ZERO,
        formation: FormationData::default(),
        ..hawks(Num::ZERO, None)
    };
    // A run cast at a unit aims at its place: at (−20, 0, 20), it enters at the corner of most x
    // and least z, (50, −50), as a drop zone's interval casts its run at the zone
    // (09-zero-hour.md, A drop zone's run is an interval).
    let step = Num::int(4) * SinCos::of_degrees(Num::int(45)).sin;
    for (aim, corner, toward) in [
        (
            RunAim::Point((20, 0, -20)),
            (-50, 8, 50),
            Vec3::new(step, Num::ZERO, -step),
        ),
        (
            RunAim::Unit((-20, 0, 20)),
            (50, 8, -50),
            Vec3::new(-step, Num::ZERO, step),
        ),
    ] {
        let mut game = cast_run(far.clone(), aim);
        game.step();
        let entered = aircraft(&mut game).into_iter().map(|(at, _)| at);
        let expected = Vec3::from(corner) + toward;
        assert_eq!(entered.collect::<Vec<_>>(), [expected], "{aim:?}");
        assert_eq!(Abilities::failed_calls(&mut game), []);
    }
}

#[test]
fn a_run_dives_toward_the_ground_within_its_start_and_strafes_ahead_of_its_target() {
    // A lone hawk of no drops dives from 30 m of its target to 10, strafing a bomb every 166 ms,
    // 5 ticks, up to 40 m along its heading. Entered in tick 1 at z = 96, it flies from that
    // tick, at 100 − 4t in tick t, 120 − 4t off its target at (0, −20) on the ground plane:
    // within 30 in tick 23, 28 off, it starts, sinking a meter a tick from its 8 m. In tick 24,
    // 24 off and 7 up, 25 off in the world, it strafes 40 × (30 − 25) ÷ (30 − 10) = 10 m past its
    // target, at (0, −30); its next is due in tick 29, but in tick 28, 8 off and 3 up, √73 off in
    // the world, it ends, and climbs back to its height.
    let dive = DiveData {
        start: Num::int(30),
        end: Num::int(10),
        strafe: Some(StrafeData {
            action: DeclaredName::new("bomb").unwrap(),
            every_ms: Number::Value(Scalar::Int(166)),
            length: Num::int(40),
        }),
    };
    let lone = RunEffectData {
        formation: FormationData::default(),
        dive: Some(dive),
        ..hawks(Num::ZERO, None)
    };
    let mut game = cast_run(lone, AIM);
    let mut heights = Vec::new();
    let mut strafed = Vec::new();
    for tick in 1..=30 {
        let before = craters(&mut game).len();
        game.step();
        let after = craters(&mut game);
        if after.len() > before {
            strafed.push((tick, after[before..].to_vec()));
        }
        if tick >= 22 {
            heights.push(aircraft(&mut game)[0].0.y);
        }
    }
    assert_eq!(strafed, [(24, vec![[Num::ZERO, Num::int(-30)]])]);
    let heights_expected = [8, 7, 6, 5, 4, 3, 4, 5, 6].map(Num::int);
    assert_eq!(heights, heights_expected);
    assert_eq!(Abilities::failed_calls(&mut game), []);
}

#[test]
fn a_run_drops_within_reach_after_its_doors_every_interval_at_its_targets_then_vanishes() {
    // Two bombs each, after doors of 100 ms, 3 ticks at 30 Hz, 166 ms apart, 5 ticks, within
    // 30 m, or 40 closing in, then gone.
    let drops = DropsData {
        action: DeclaredName::new("bomb").unwrap(),
        count: Number::Value(Scalar::Int(2)),
        every_ms: Number::Value(Scalar::Int(166)),
        door_ms: Some(Number::Value(Scalar::Int(100))),
        reach: Num::int(30),
        early: Num::int(10),
        tries: None,
        ends: RunEnd::Vanishes,
    };
    // With no convergence each aircraft drops at the point plus its offset in the V, the lead at
    // (0, −20), the arms (±10, 10) off at (±10, −10), each along its own line, tested before it
    // moves in each tick: the lead, entered in tick 1 at z = 96, flies from that tick, at
    // 100 − 4t in tick t, the arms, entered in tick 3 at 98, from that tick, at 110 − 4t, each
    // 120 − 4t off its target. Inbound from its third test, each comes within 40 in tick 21, 36
    // off, drops in tick 24, 24 off, and 29, 4 off, and goes in tick 34. With all converging,
    // the arms drop at the point too, √(10² + (130 − 4t)²) off: within 40 in tick 23, 38 along,
    // they drop in ticks 26 and 31 and go in 36.
    let at = |x: i64, z: i64| [Num::int(x), Num::int(z)];
    let spread = vec![
        (24, vec![at(0, -20), at(10, -10), at(-10, -10)]),
        (29, vec![at(0, -20), at(10, -10), at(-10, -10)]),
    ];
    let converged = vec![
        (24, vec![at(0, -20)]),
        (26, vec![at(0, -20); 2]),
        (29, vec![at(0, -20)]),
        (31, vec![at(0, -20); 2]),
    ];
    let cases = [
        (Num::ZERO, spread, [(33, 3), (34, 0)]),
        (Num::ONE, converged, [(35, 2), (36, 0)]),
    ];
    for (converge, expected, flying) in cases {
        let mut game = cast_run(hawks(converge, Some(drops.clone())), AIM);
        let mut dropped = Vec::new();
        let mut alive = Vec::new();
        for tick in 1..=40 {
            let before = craters(&mut game).len();
            game.step();
            let after = craters(&mut game);
            if after.len() > before {
                dropped.push((tick, after[before..].to_vec()));
            }
            alive.push((tick, aircraft(&mut game).len()));
        }
        assert_eq!(dropped, expected, "{converge:?}");
        for (tick, count) in flying {
            assert_eq!(alive[tick - 1], (tick, count), "{converge:?}");
        }
        assert_eq!(game.resource::<Deaths>().iter().count(), 0);
        assert_eq!(Abilities::failed_calls(&mut game), []);
    }
}

#[test]
fn a_run_aimed_at_a_wall_drops_on_the_open_ground_nearest_within_its_reach() {
    // Cells of 2 m from (−31, −31), a wall over z from −24 to −18, and craters that walk, of a
    // quarter meter: cells from z = −25 to −17, which the wall reaches into, are blocked, and the
    // nearest open centers to the aim (0, −20) are (0, −16), 4 m off, and (0, −26), 6 m off. A lone
    // hawk of one bomb within 30 m drops in tick 24 (04-capabilities/airfields.md, A run's aim may
    // move to open ground).
    let dropped_at = |open: Option<(i64, &str)>| {
        let run = RunEffectData {
            formation: FormationData::default(),
            drops: Some(DropsData {
                action: DeclaredName::new("bomb").unwrap(),
                count: Number::Value(Scalar::Int(1)),
                every_ms: Number::Value(Scalar::Int(500)),
                door_ms: None,
                reach: Num::int(30),
                early: Num::ZERO,
                tries: None,
                ends: RunEnd::FliesOff,
            }),
            open: open.map(|(within, unit_type)| RunOpenData {
                within: Num::int(within),
                unit_type: DeclaredName::new(unit_type).unwrap(),
            }),
            ..hawks(Num::ZERO, None)
        };
        let mut game = cast_armed_run(run, AIM, &RUNS, |game| {
            let crater = game
                .resource::<MatchNames>()
                .named((TypeScope::Mode, "crater"));
            let crater: UnitType = crater.unwrap();
            let walker = Walker {
                layer: Layer::FIRST,
                radius: Distance::new(Num::from_bits(Num::ONE.to_bits() / 4)).unwrap(),
                tramples: false,
                surfaces: Surfaces::FIRST,
            };
            let area = [[-10, -24], [10, -24], [10, -18], [-10, -18]];
            let wall = Wall {
                layer: Layer::FIRST,
                surface: None,
                area: Polygon::new(area.map(|at| at.map(Num::int))).unwrap(),
            };
            Navigation::load_walled(game, Num::int(2), [-31, -31], [31, 31], [walker], &[wall]);
            Units::give_type(game, crater, walker);
        });
        for _ in 1..=30 {
            game.step();
        }
        assert_eq!(Abilities::failed_calls(&mut game), []);
        craters(&mut game)
    };
    let at = |x: i64, z: i64| vec![[Num::int(x), Num::int(z)]];
    // Within 5 m it drops at the nearest open center; within 3 m, short of it, of no reach, or
    // for a hawk, which does not walk, at its aim in the wall.
    assert_eq!(dropped_at(Some((5, "crater"))), at(0, -16));
    assert_eq!(dropped_at(Some((3, "crater"))), at(0, -20));
    assert_eq!(dropped_at(None), at(0, -20));
    assert_eq!(dropped_at(Some((5, "hawk"))), at(0, -20));
}

#[test]
fn a_run_out_of_reach_with_drops_left_approaches_again_up_to_its_tries() {
    // A lone hawk of two bombs 500 ms apart, 15 ticks, after the least doors of a tick, within
    // 30 m, of `tries` new approaches, flying off at the end.
    let lone = |tries: i64| RunEffectData {
        formation: FormationData::default(),
        drops: Some(DropsData {
            action: DeclaredName::new("bomb").unwrap(),
            count: Number::Value(Scalar::Int(2)),
            every_ms: Number::Value(Scalar::Int(500)),
            door_ms: None,
            reach: Num::int(30),
            early: Num::ZERO,
            tries: Some(Number::Value(Scalar::Int(tries))),
            ends: RunEnd::FliesOff,
        }),
        ..hawks(Num::ZERO, None)
    };
    // Within 30 of the point, 120 − 4t off in tick t, from tick 23, it drops in tick 24, 24 off;
    // in tick 39 its next drop finds it 36 past. Of no try it flies on along −z, at 100 − 4t, and
    // leaves in tick 50, as its next step would pass the bounds' −100. Of one, it turns at once,
    // of no turn rate, flies back to the point on wings, drops its second bomb in tick 44, flies
    // off along +z 15 ticks later and leaves in tick 80.
    let at = [Num::ZERO, Num::int(-20)];
    let cases = [
        (0, vec![(24, vec![at])], Some(50)),
        (1, vec![(24, vec![at]), (44, vec![at])], Some(80)),
    ];
    for (tries, expected, leaves) in cases {
        let mut game = cast_run(lone(tries), AIM);
        let mut dropped = Vec::new();
        let mut gone = None;
        for tick in 1..=300 {
            let before = craters(&mut game).len();
            game.step();
            let after = craters(&mut game);
            if after.len() > before {
                dropped.push((tick, after[before..].to_vec()));
            }
            if gone.is_none() && aircraft(&mut game).is_empty() {
                gone = Some(tick);
            }
        }
        assert_eq!((dropped, gone), (expected, leaves), "{tries}");
        assert_eq!(game.resource::<Deaths>().iter().count(), 0);
        assert_eq!(Abilities::failed_calls(&mut game), []);
    }
}

#[test]
fn a_drops_delivery_sets_out_from_its_aircraft_and_its_end_runs_where_it_lands() {
    // The lone hawk of `a_run_out_of_reach_with_drops_left_approaches_again_up_to_its_tries`
    // drops in tick 24, at z = 100 − 4 × 24 = 4 as the tick starts, 8 m up: its shell, launched
    // before the tick's launches, stands there in that tick, falls a meter a tick from tick 25,
    // meets the ground in tick 32, and its end spawns a crater where it fell, not at the run's
    // target.
    let mut run = hawks(Num::ZERO, None);
    run.formation = FormationData::default();
    run.drops = Some(DropsData {
        action: DeclaredName::new("falling_bomb").unwrap(),
        count: Number::Value(Scalar::Int(1)),
        every_ms: Number::Value(Scalar::Int(500)),
        door_ms: None,
        reach: Num::int(30),
        early: Num::ZERO,
        tries: None,
        ends: RunEnd::FliesOff,
    });
    let mut game = cast_run(run, AIM);
    let mut shells = Vec::new();
    let mut dropped = Vec::new();
    for tick in 1..=40 {
        let before = craters(&mut game).len();
        game.step();
        let after = craters(&mut game);
        if after.len() > before {
            dropped.push((tick, after[before..].to_vec()));
        }
        for at in Projectiles::projectiles(&game) {
            shells.push((tick, at));
        }
    }
    let fell: Vec<_> = (24..=31)
        .map(|tick| (tick, Vec3::new(Num::ZERO, Num::int(32 - tick), Num::int(4))))
        .collect();
    assert_eq!(shells, fell);
    assert_eq!(dropped, [(32, vec![[Num::ZERO, Num::int(4)]])]);
    assert_eq!(Abilities::failed_calls(&mut game), []);
}

#[test]
fn an_orbit_circles_its_target_fires_at_its_mark_and_takes_only_its_players_aims() {
    // A lone hawk of a gun of 500 m circles the origin 100 m round, led by 3/4, for a
    // second, 30 ticks, its mark within 20 m, looking every 100 ms, 3 ticks, 5 m about its mark,
    // its shot walking 120 m a second, 4 m a tick, and bombing it, of no spread, once it stood
    // past 100 ms. Entered in tick 1 at z = 96, within its radius, it circles at once, till tick
    // 31; an enemy stands 3 m off the origin.
    let orbit = OrbitData {
        radius: Num::int(100),
        lead: Num::int(3) / Num::int(4),
        time_ms: Number::Value(Scalar::Int(1000)),
        fire: OrbitFireData {
            reach: Num::int(20),
            sight: Num::int(5),
            clear: Num::ZERO,
            every_ms: Number::Value(Scalar::Int(100)),
            speed: Num::int(120),
            lag_ms: Number::Value(Scalar::Int(100)),
            second: Some(SecondData {
                action: DeclaredName::new("bomb").unwrap(),
                spread: Num::ZERO,
            }),
        },
    };
    let lone = RunEffectData {
        formation: FormationData::default(),
        orbit: Some(orbit),
        ..hawks(Num::ZERO, None)
    };
    let mut ordered = RUNS.to_vec();
    ordered.push(Capability::Orders);
    let mut game = cast_armed_run(lone, RunAim::Point((0, 0, 0)), &ordered, |game| {
        let gun = TestWeapon {
            rate: Rate::period([Ticks::new(10)]),
            damage: WeaponDamage::amount([Num::ONE]),
            ..TestWeapon::new(
                Filter::of_match_relations(game, RelationSet::Enemies),
                ActionRange::meters(Num::int(500)),
                Ticks::ZERO,
            )
        };
        let gun = Combat::add_weapon(game, gun);
        let hawk: UnitType = game
            .resource::<MatchNames>()
            .named((TypeScope::Mode, "hawk"))
            .unwrap();
        let slot = (gun, SlotKind::new(0), Some(Rank::FIRST));
        Units::give_type(game, hawk, ActionSlots::new([slot]));
    });
    let enemy = Spawn::named(&game, "combatant", (3, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    let mut craters_at = Vec::new();
    let mut step = |game: &mut Match, tick: u32, orders: Option<OrdersDirective>| {
        let before = craters(game).len();
        match orders {
            Some(directive) => {
                let id = flier(game);
                Production::tick_ordering(game, 0, id, directive);
            }
            None => game.step(),
        }
        let after = craters(game);
        if after.len() > before {
            craters_at.push((tick, after[before..].to_vec()));
        }
    };
    let target = |game: &mut Match| {
        let id = flier(game);
        game.part::<ActionProgress>(id).attack_target()
    };
    // It circles from tick 1, its shot at the origin, and looks first in tick 2, the match's
    // third, the first count of ticks its 3 divides, finding the enemy within 5 m of its mark at
    // the origin.
    let circles = |game: &mut Match| {
        let id = flier(game);
        game.part::<Run>(id).circles_until()
    };
    assert_eq!(game.resource::<SimTick>().start(), Tick::new(2));
    step(&mut game, 1, None);
    assert_eq!(target(&mut game), None);
    // It circles for its 1000 ms, 30 ticks, until the match's tick 32, its tick 31.
    assert_eq!(circles(&mut game), Some(Tick::new(32)));
    step(&mut game, 2, None);
    assert_eq!(target(&mut game), Some(AttackAim::Enemy(enemy)));
    // A move of it in tick 3, 50 m south, aims its mark 20 m south, and an attack of it drops.
    let south = OrdersDirective::Move {
        to: GroundPoint {
            x: Num::ZERO,
            z: Num::int(50),
        },
    };
    let dropped = |game: &Match| {
        let dropped = game.resource::<DroppedOrders<OrderDropCause>>();
        let dropped = dropped.iter().map(|drop| (drop.unit, drop.cause));
        dropped.collect::<Vec<_>>()
    };
    step(&mut game, 3, Some(south));
    assert_eq!(dropped(&game), []);
    let attack = OrdersDirective::Attack { target: enemy };
    step(&mut game, 4, Some(attack));
    let hawk = flier(&mut game);
    assert_eq!(dropped(&game), [(Some(hawk), OrderDropCause::AimOnly)]);
    assert_eq!(target(&mut game), Some(AttackAim::Enemy(enemy)));
    // Its gun struck the enemy once, for 1 of its 500, its next shot 10 ticks on.
    assert_eq!(game.part::<Life>(enemy).current(), Num::int(499));
    // Its look in tick 5 finds no unit about its new mark: it aims at its shot, which stood at
    // the origin from tick 1, 4 ticks, past 3, so it bombs there too; then the shot walks 4 m a
    // tick south, standing at the mark from tick 10, past 3 ticks at the look in tick 14, and at
    // each look on.
    step(&mut game, 5, None);
    assert_eq!(target(&mut game), Some(AttackAim::Ground(Vec3::ZERO)));
    for tick in 6..=30 {
        step(&mut game, tick, None);
    }
    let origin = vec![[Num::ZERO, Num::ZERO]];
    let mark = vec![[Num::ZERO, Num::int(20)]];
    let expected: Vec<_> = [(5, origin)]
        .into_iter()
        .chain([14, 17, 20, 23, 26, 29].map(|tick| (tick, mark.clone())))
        .collect();
    assert_eq!(craters_at, expected);
    let id = flier(&mut game);
    assert_eq!(
        game.part::<ActionProgress>(id).attack_target(),
        Some(AttackAim::Ground(Vec3::new(
            Num::ZERO,
            Num::ZERO,
            Num::int(20)
        )))
    );
    assert!(game.try_part::<FliesOff>(id).is_none());
    // In tick 31 its time is up: it ceases fire and flies off.
    game.step();
    assert_eq!(game.part::<ActionProgress>(id).attack_target(), None);
    assert_eq!(game.part::<Run>(id).circles_until(), None);
    assert!(game.try_part::<FliesOff>(id).is_some());
    assert_eq!(Abilities::failed_calls(&mut game), []);
}

/// The one living aircraft of a run.
fn flier(game: &mut Match) -> StableId {
    let mut fliers = game.query_filtered::<&StableId, (With<Run>, Without<Dead>)>();
    let mut ids = fliers.iter(game).copied();
    let id = ids.next().expect("an aircraft flies");
    assert_eq!(ids.next(), None);
    id
}
