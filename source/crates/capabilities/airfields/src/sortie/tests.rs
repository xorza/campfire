use campfire_common::{Tick, Ticks};
use campfire_math::{Num, Rounding, Vec3};
use campfire_units::{Facing, FlightGoal, ForcedStep};

use crate::sortie::{Home, RunwayAsk, Sortie, SortieInputs, SortieStep, Taxi};
use crate::sortie_data::SortieSpec;

/// A step of `quarters` quarters of a meter a tick.
fn step(quarters: i64) -> ForcedStep {
    ForcedStep::new(Num::from_bits(quarters * (Num::ONE.to_bits() / 4))).unwrap()
}

const fn point(x: i64, z: i64) -> Vec3 {
    Vec3::new(Num::int(x), Num::ZERO, Num::int(z))
}

/// A sortie that pauses 5 ticks, gains a quarter of a meter a tick as it rolls, taxis half a
/// meter a tick and goes home after 10 idle ticks.
fn spec() -> SortieSpec {
    SortieSpec {
        pause: Ticks::new(5),
        acceleration: step(1),
        taxi_step: step(2),
        idle: Some(Ticks::new(10)),
        stranded: None,
        attack_drive: None,
        home_drive: false,
        aim_offset: None,
    }
}

const PREP: Vec3 = point(2, 1);
const PARKED: Vec3 = point(2, 3);
const START: Vec3 = point(0, 0);
const END: Vec3 = point(10, 0);
const APPROACH: Vec3 = point(30, 0);

/// An airfield whose runway runs 10 m along +x from the origin, its approach 20 m past its end
/// and 8 m up, with a climb of 1 m a tick, a landing step of 1 m and a free runway.
fn field() -> Home {
    Home::Field {
        prep: PREP,
        parked: PARKED,
        parked_facing: Facing::of(Num::int(90)),
        start: START,
        end: END,
        approach: APPROACH,
        approach_height: Num::int(8),
        climb: Num::ONE,
        landing: Some(step(4)),
        runway_free: true,
    }
}

/// A unit at the runway's start at tick 4, still, with no order, its clips full, its own step
/// 1 m a tick, and a reload of none.
fn inputs(home: Home) -> SortieInputs {
    SortieInputs {
        now: Tick::new(4),
        at: START,
        moving: false,
        aims: false,
        going: None,
        docks: false,
        empty: false,
        move_step: Some(step(4)),
        reload: Ticks::ZERO,
        home,
    }
}

#[test]
fn a_sortie_steps_by_its_state_and_what_its_unit_and_its_airfield_hold() {
    let spec = spec();
    let to = SortieStep::to;
    let taxi = |to: Vec3| Some(Taxi { to, step: step(2) });
    let Home::Field { parked_facing, .. } = field() else {
        unreachable!()
    };
    let held_runway = match field() {
        Home::Field {
            runway_free: _,
            prep,
            parked,
            parked_facing,
            start,
            end,
            approach,
            approach_height,
            climb,
            landing,
        } => Home::Field {
            runway_free: false,
            prep,
            parked,
            parked_facing,
            start,
            end,
            approach,
            approach_height,
            climb,
            landing,
        },
        other => other,
    };
    let no_landing = match field() {
        Home::Field {
            landing: _,
            prep,
            parked,
            parked_facing,
            start,
            end,
            approach,
            approach_height,
            climb,
            runway_free,
        } => Home::Field {
            landing: None,
            prep,
            parked,
            parked_facing,
            start,
            end,
            approach,
            approach_height,
            climb,
            runway_free,
        },
        other => other,
    };
    let still = inputs(field());
    let moving = SortieInputs {
        moving: true,
        ..still
    };
    let away = point(50, 50);
    let ordered = SortieInputs {
        going: Some(away),
        ..still
    };
    let go_home = SortieStep {
        drop_target: true,
        route_to: Some(APPROACH),
        ..to(Sortie::Home)
    };
    let climbing = |climb: Num| {
        Some(FlightGoal::Toward {
            height: Num::int(8),
            climb,
        })
    };
    let quarter = step(1).get();
    // Half way down the runway its lift is (1 − 5 / 10)² = 1/4 of its climb of 1 m a tick; at
    // the runway's end all of it.
    let half_way = point(5, 0);
    // Over the approach at 5 m, 20 m from the runway's end, at a landing step of 1 m: it sinks
    // 5 × 1 / 20 = 1/4 m a tick.
    let above = Vec3::new(Num::int(30), Num::int(5), Num::ZERO);
    let over_end = Vec3::new(Num::int(10), Num::int(5), Num::ZERO);
    let sinking = |climb: Num| {
        Some(FlightGoal::Toward {
            height: Num::ZERO,
            climb,
        })
    };
    let aloft = Vec3::new(Num::int(3), Num::int(7), Num::int(4));
    let below = point(3, 4);
    // Its airfield stood at (−20, 0, 6): one stranded circles there, and one of a producer of no
    // runways where it stands.
    let stood = point(-20, 6);
    let strand_at = |at: Vec3| SortieStep {
        drop_target: true,
        route_to: Some(at),
        ..to(Sortie::Stranded { at })
    };
    let strand = strand_at(stood);
    let gone = SortieInputs {
        at: aloft,
        ..inputs(Home::Gone { stood })
    };
    let no_runways = SortieInputs {
        at: aloft,
        ..inputs(Home::NoRunways)
    };
    let idle = |since: u64| Sortie::Flying {
        idle_since: Some(Tick::new(since)),
    };
    let pause = Sortie::Pause {
        until: Tick::new(5),
    };
    let rolling = |quarters: i64| Sortie::Roll {
        step: step(quarters),
    };
    let reloading = Sortie::Reload {
        from: Tick::new(0),
        until: Tick::new(5),
    };
    let at_tick = |now: u64, inputs: SortieInputs| SortieInputs {
        now: Tick::new(now),
        ..inputs
    };

    let cases: Vec<(&str, Sortie, SortieInputs, SortieStep)> = vec![
        // From its place to the air.
        (
            "parked with no order",
            Sortie::Parked,
            still,
            to(Sortie::Parked),
        ),
        (
            "parked, ordered to a place",
            Sortie::Parked,
            ordered,
            to(Sortie::Waiting),
        ),
        (
            "parked, aiming",
            Sortie::Parked,
            SortieInputs {
                aims: true,
                ..still
            },
            to(Sortie::Waiting),
        ),
        (
            "waiting, its runway free",
            Sortie::Waiting,
            still,
            SortieStep {
                runway: Some(RunwayAsk::Take),
                dash: taxi(PREP),
                ..to(Sortie::ToPrep)
            },
        ),
        (
            "waiting, its runway held",
            Sortie::Waiting,
            inputs(held_runway),
            to(Sortie::Waiting),
        ),
        (
            "to prep, moving",
            Sortie::ToPrep,
            moving,
            to(Sortie::ToPrep),
        ),
        (
            "to prep, there",
            Sortie::ToPrep,
            still,
            SortieStep {
                dash: taxi(START),
                ..to(Sortie::ToStart)
            },
        ),
        (
            "to start, moving",
            Sortie::ToStart,
            moving,
            to(Sortie::ToStart),
        ),
        // It faces down its runway, along +x, and pauses 5 ticks from tick 4.
        (
            "to start, there",
            Sortie::ToStart,
            still,
            SortieStep {
                facing: Some(Facing::of(Num::ZERO)),
                ..to(Sortie::Pause {
                    until: Tick::new(9),
                })
            },
        ),
        ("pause, a tick before its end", pause, still, to(pause)),
        // Its roll starts at its acceleration, a quarter of a meter, below its own step of 1 m.
        (
            "pause, at its end",
            pause,
            at_tick(
                5,
                SortieInputs {
                    at: half_way,
                    ..still
                },
            ),
            SortieStep {
                goal: climbing(quarter),
                dash: Some(Taxi {
                    to: APPROACH,
                    step: step(1),
                }),
                ..to(rolling(1))
            },
        ),
        (
            "pause, at its end, with no step",
            pause,
            at_tick(
                5,
                SortieInputs {
                    move_step: None,
                    ..still
                },
            ),
            to(pause),
        ),
        // A roll gains a quarter a tick, to its own step at the most, and keeps its runway to
        // its end.
        (
            "roll, half way",
            rolling(1),
            SortieInputs {
                at: half_way,
                ..moving
            },
            SortieStep {
                goal: climbing(quarter),
                dash: Some(Taxi {
                    to: APPROACH,
                    step: step(2),
                }),
                ..to(rolling(2))
            },
        ),
        (
            "roll, at its own step, at the runway's end",
            rolling(4),
            SortieInputs { at: END, ..moving },
            SortieStep {
                runway: Some(RunwayAsk::Release),
                goal: climbing(Num::ONE),
                dash: Some(Taxi {
                    to: APPROACH,
                    step: step(4),
                }),
                ..to(rolling(4))
            },
        ),
        (
            "roll, slowed to no step",
            rolling(3),
            SortieInputs {
                at: half_way,
                move_step: None,
                ..moving
            },
            SortieStep {
                goal: climbing(quarter),
                dash: Some(Taxi {
                    to: APPROACH,
                    step: step(3),
                }),
                ..to(rolling(3))
            },
        ),
        (
            "roll, its move over",
            rolling(4),
            SortieInputs {
                at: APPROACH,
                ..still
            },
            SortieStep {
                runway: Some(RunwayAsk::Release),
                goal: Some(FlightGoal::Height),
                ..to(Sortie::FLYING)
            },
        ),
        // In the air: idle from the tick it has no order, home after 10 idle ticks or empty.
        ("flying, idle from now", Sortie::FLYING, still, to(idle(4))),
        ("flying, ordered", idle(1), ordered, to(Sortie::FLYING)),
        (
            "flying, idle a tick short",
            idle(4),
            at_tick(13, still),
            to(idle(4)),
        ),
        (
            "flying, idle its time",
            idle(4),
            at_tick(14, still),
            go_home,
        ),
        (
            "flying, empty",
            Sortie::FLYING,
            SortieInputs {
                empty: true,
                ..ordered
            },
            go_home,
        ),
        (
            "flying, ordered to dock",
            Sortie::FLYING,
            SortieInputs {
                docks: true,
                ..still
            },
            go_home,
        ),
        (
            "home, ordered to dock where its walk ended",
            Sortie::Home,
            SortieInputs {
                docks: true,
                going: None,
                ..still
            },
            go_home,
        ),
        (
            "stranded, with a home again",
            Sortie::Stranded { at: below },
            still,
            go_home,
        ),
        // On its way home.
        (
            "home, on its way",
            Sortie::Home,
            SortieInputs {
                going: Some(APPROACH),
                ..still
            },
            to(Sortie::Home),
        ),
        (
            "home, at its approach",
            Sortie::Home,
            still,
            SortieStep {
                goal: climbing(Num::ONE),
                ..to(Sortie::Approach)
            },
        ),
        (
            "home, ordered away",
            Sortie::Home,
            ordered,
            to(Sortie::FLYING),
        ),
        (
            "home, aiming",
            Sortie::Home,
            SortieInputs {
                aims: true,
                going: Some(APPROACH),
                ..still
            },
            to(Sortie::FLYING),
        ),
        (
            "home, ordered away, empty",
            Sortie::Home,
            SortieInputs {
                empty: true,
                ..ordered
            },
            go_home,
        ),
        // Down to its place.
        (
            "approach, its runway free",
            Sortie::Approach,
            SortieInputs { at: above, ..still },
            SortieStep {
                runway: Some(RunwayAsk::Take),
                goal: sinking(quarter),
                dash: Some(Taxi {
                    to: END,
                    step: step(4),
                }),
                ..to(Sortie::Descent)
            },
        ),
        (
            "approach, over the runway's end",
            Sortie::Approach,
            SortieInputs {
                at: over_end,
                ..still
            },
            SortieStep {
                runway: Some(RunwayAsk::Take),
                goal: sinking(Num::int(5)),
                dash: Some(Taxi {
                    to: END,
                    step: step(4),
                }),
                ..to(Sortie::Descent)
            },
        ),
        (
            "approach, its runway held",
            Sortie::Approach,
            inputs(held_runway),
            to(Sortie::Approach),
        ),
        (
            "approach, its runway free, above the approach's height",
            Sortie::Approach,
            SortieInputs {
                at: Vec3::new(Num::int(30), Num::int(8) + Num::EPSILON, Num::ZERO),
                ..still
            },
            to(Sortie::Approach),
        ),
        (
            "approach, its runway free, at the approach's height",
            Sortie::Approach,
            SortieInputs {
                at: Vec3::new(Num::int(30), Num::int(8), Num::ZERO),
                ..still
            },
            SortieStep {
                runway: Some(RunwayAsk::Take),
                // 8 m over the 20 m to the runway's end at 1 m a tick: 0.4 m a tick, up to the bit.
                goal: sinking(
                    Num::int(8)
                        .checked_mul_div(Num::ONE, Num::int(20), Rounding::Ceiling)
                        .unwrap(),
                ),
                dash: Some(Taxi {
                    to: END,
                    step: step(4),
                }),
                ..to(Sortie::Descent)
            },
        ),
        (
            "approach, with no step",
            Sortie::Approach,
            inputs(no_landing),
            to(Sortie::Approach),
        ),
        (
            "descent, moving",
            Sortie::Descent,
            moving,
            to(Sortie::Descent),
        ),
        (
            "descent, down",
            Sortie::Descent,
            still,
            SortieStep {
                goal: Some(FlightGoal::Ground),
                dash: Some(Taxi {
                    to: START,
                    step: step(4),
                }),
                ..to(Sortie::Landing)
            },
        ),
        (
            "descent, down, with no step",
            Sortie::Descent,
            inputs(no_landing),
            to(Sortie::Descent),
        ),
        (
            "landing, moving",
            Sortie::Landing,
            moving,
            to(Sortie::Landing),
        ),
        (
            "landing, at the start",
            Sortie::Landing,
            still,
            SortieStep {
                runway: Some(RunwayAsk::Release),
                dash: taxi(PREP),
                ..to(Sortie::BackToPrep)
            },
        ),
        (
            "back to prep, moving",
            Sortie::BackToPrep,
            moving,
            to(Sortie::BackToPrep),
        ),
        (
            "back to prep, there",
            Sortie::BackToPrep,
            still,
            SortieStep {
                dash: taxi(PARKED),
                ..to(Sortie::BackToPlace)
            },
        ),
        (
            "back to place, moving",
            Sortie::BackToPlace,
            moving,
            to(Sortie::BackToPlace),
        ),
        (
            "back to place, there, its clips full",
            Sortie::BackToPlace,
            still,
            SortieStep {
                facing: Some(parked_facing),
                ..to(Sortie::Parked)
            },
        ),
        (
            "back to place, there, a reload of 6 ticks",
            Sortie::BackToPlace,
            SortieInputs {
                reload: Ticks::new(6),
                ..still
            },
            SortieStep {
                facing: Some(parked_facing),
                ..to(Sortie::Reload {
                    from: Tick::new(4),
                    until: Tick::new(10),
                })
            },
        ),
        (
            "reload, a tick before its end",
            reloading,
            still,
            to(reloading),
        ),
        (
            "reload, at its end",
            reloading,
            at_tick(5, still),
            to(Sortie::Parked),
        ),
        // With no airfield: one that goes home circles where its airfield stood, and a producer
        // of no runways strands only one already on its way home, where it stands.
        ("home, its airfield gone", Sortie::Home, gone, strand),
        (
            "home, a producer of no runways",
            Sortie::Home,
            no_runways,
            strand_at(below),
        ),
        (
            "flying, empty, its airfield gone",
            Sortie::FLYING,
            SortieInputs {
                empty: true,
                ..gone
            },
            strand,
        ),
        (
            "flying, idle its time, its airfield gone",
            idle(4),
            at_tick(14, gone),
            strand,
        ),
        (
            "flying, its airfield gone",
            Sortie::FLYING,
            gone,
            to(idle(4)),
        ),
        (
            "flying, empty, a producer of no runways",
            Sortie::FLYING,
            SortieInputs {
                empty: true,
                ..no_runways
            },
            to(idle(4)),
        ),
        (
            "stranded, no order",
            Sortie::Stranded { at: away },
            gone,
            to(Sortie::Stranded { at: away }),
        ),
        (
            "stranded, ordered to where it circles",
            Sortie::Stranded { at: away },
            SortieInputs {
                going: Some(away),
                ..gone
            },
            to(Sortie::Stranded { at: away }),
        ),
        (
            "stranded, ordered away",
            Sortie::Stranded { at: below },
            SortieInputs {
                going: Some(away),
                ..gone
            },
            to(Sortie::FLYING),
        ),
        (
            "stranded, ordered away, empty",
            Sortie::Stranded { at: away },
            SortieInputs {
                aims: true,
                empty: true,
                ..gone
            },
            strand,
        ),
        (
            "parked, its airfield gone",
            Sortie::Parked,
            SortieInputs {
                going: Some(away),
                ..gone
            },
            to(Sortie::Parked),
        ),
        (
            "reload, its airfield gone",
            reloading,
            at_tick(5, gone),
            to(reloading),
        ),
    ];
    for (name, sortie, inputs, step) in cases {
        assert_eq!(sortie.next(&spec, &inputs), step, "{name}");
    }
    // Its afterburners burn through its pause and its roll, the sixth and seventh states, and
    // in no other.
    let states = [
        Sortie::FLYING,
        Sortie::Parked,
        Sortie::Waiting,
        Sortie::ToPrep,
        Sortie::ToStart,
        Sortie::Pause {
            until: Tick::new(3),
        },
        Sortie::Roll { step: step(4) },
        Sortie::Home,
        Sortie::Approach,
        Sortie::Descent,
        Sortie::Landing,
        Sortie::BackToPrep,
        Sortie::BackToPlace,
        reloading,
        Sortie::Stranded { at: away },
    ];
    let burning = states.map(Sortie::burns);
    let mut expected = [false; 15];
    expected[5] = true;
    expected[6] = true;
    assert_eq!(burning, expected);
    // It goes home on its way to the approach, circling there and stranded, the eighth, ninth and
    // last, and in no other.
    let home = states.map(Sortie::goes_home);
    let mut expected = [false; 15];
    expected[7] = true;
    expected[8] = true;
    expected[14] = true;
    assert_eq!(home, expected);
}
