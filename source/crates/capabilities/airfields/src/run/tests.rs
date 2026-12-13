use campfire_common::{Tick, Ticks};
use campfire_math::{Num, Vec3};
use campfire_values::{ActionId, Rank};

use crate::run::{RunDelivery, RunPhase, RunStep};
use crate::run_drops::RunDrops;
use crate::run_end::RunEnd;

/// Two drops 3 ticks apart after doors of 2, within 10 m, 15 closing in, one new approach, then
/// gone, at the origin.
fn delivery(early: i64) -> RunDelivery {
    let drops = RunDrops {
        action: ActionId::new(0),
        rank: Rank::FIRST,
        count: 2,
        every: Ticks::new(3),
        door: Ticks::new(2),
        reach: Num::int(10),
        early: Num::int(early),
        tries: 1,
        ends: RunEnd::Vanishes,
    };
    RunDelivery::new(drops, Vec3::ZERO, Vec3::ZERO)
}

/// A place `x` meters along x, 50 up, whose height the test of reach drops.
const fn x(meters: i64) -> Vec3 {
    Vec3::new(Num::int(meters), Num::int(50), Num::ZERO)
}

/// The point ahead an aircraft turns for.
const AHEAD: Vec3 = Vec3::new(Num::int(-40), Num::ZERO, Num::ZERO);

/// Steps `run` in tick `now` at `meters` along x, arrived or not, ahead as `AHEAD`.
fn step(run: &mut RunDelivery, now: u64, meters: i64, arrived: bool) -> RunStep {
    run.step(Tick::new(now), x(meters), arrived, || Some(AHEAD))
}

#[test]
fn a_delivery_drops_within_reach_after_its_doors_every_interval_and_then_ends() {
    let mut run = delivery(5);
    // 20 m off, first tested, it is not inbound, and 20 is not below 10.
    assert_eq!(step(&mut run, 0, 20, false), RunStep::Holds);
    // 14 m off, inbound from 20, its reach is 10 + 5: in reach, its doors open till tick 1 + 2.
    assert_eq!(step(&mut run, 1, 14, false), RunStep::Delivers);
    assert_eq!(run.phase, RunPhase::Delivering { next: Tick::new(3) });
    assert_eq!(step(&mut run, 2, 8, false), RunStep::Holds);
    // At tick 3, 2 m off, it drops; the next comes 3 later.
    assert_eq!(step(&mut run, 3, 2, false), RunStep::Drops);
    assert_eq!(
        (run.left, run.phase),
        (1, RunPhase::Delivering { next: Tick::new(6) })
    );
    // At tick 6, 7 m past, outbound, its reach is 10, and 7 is below: its last drop.
    assert_eq!(step(&mut run, 6, -7, false), RunStep::Drops);
    assert_eq!(run.left, 0);
    // At tick 9, with none left, it goes as its drops end, wherever it is.
    assert_eq!(
        step(&mut run, 9, -60, false),
        RunStep::Ends(RunEnd::Vanishes)
    );
    // Of no early reach, 14 m off is out of reach as it closes in; exactly 10 too, as a reach
    // admits strictly within.
    let mut run = delivery(0);
    assert_eq!(step(&mut run, 0, 20, false), RunStep::Holds);
    assert_eq!(step(&mut run, 1, 14, false), RunStep::Holds);
    assert_eq!(step(&mut run, 2, 10, false), RunStep::Holds);
    assert_eq!(step(&mut run, 3, 9, false), RunStep::Delivers);
}

#[test]
fn a_delivery_out_of_reach_turns_and_approaches_again_up_to_its_tries() {
    let mut run = delivery(5);
    step(&mut run, 0, 20, false);
    step(&mut run, 1, 14, false);
    assert_eq!(step(&mut run, 3, 2, false), RunStep::Drops);
    // At tick 6, 12 m past, outbound, out of reach of 10 with a drop left: its first new
    // approach, ahead.
    assert_eq!(
        step(&mut run, 6, -12, false),
        RunStep::Turns { ahead: AHEAD }
    );
    assert_eq!((run.tried, run.phase), (1, RunPhase::Turning));
    assert_eq!(step(&mut run, 7, -30, false), RunStep::Holds);
    assert_eq!(step(&mut run, 8, -40, true), RunStep::Returns);
    assert_eq!(run.phase, RunPhase::Approach);
    // Back 5 m off, inbound from 12: in reach, and its doors open again.
    assert_eq!(step(&mut run, 9, -5, false), RunStep::Delivers);
    // At tick 11, 12 m off, out of reach again, past its one try: it ends, and asks for no
    // point ahead.
    let mut asked = false;
    let ended = run.step(Tick::new(11), x(12), false, || {
        asked = true;
        Some(AHEAD)
    });
    assert_eq!(
        (ended, asked, run.tried),
        (RunStep::Ends(RunEnd::Vanishes), false, 2)
    );
    // One that cannot turn ends at its first new approach.
    let mut run = delivery(5);
    step(&mut run, 0, 20, false);
    step(&mut run, 1, 14, false);
    step(&mut run, 3, 2, false);
    let ended = run.step(Tick::new(6), x(-12), false, || None);
    assert_eq!(ended, RunStep::Ends(RunEnd::Vanishes));
}

#[test]
fn an_approach_that_arrives_short_of_reach_approaches_again() {
    // Of no early reach, 20 m off and arrived where it flew, it approaches again; once past its
    // try, arriving short ends it.
    let mut run = delivery(0);
    assert_eq!(step(&mut run, 0, 20, false), RunStep::Holds);
    assert_eq!(step(&mut run, 1, 20, true), RunStep::Turns { ahead: AHEAD });
    assert_eq!(step(&mut run, 2, -40, true), RunStep::Returns);
    assert_eq!(step(&mut run, 3, 15, true), RunStep::Ends(RunEnd::Vanishes));
    assert_eq!(run.tried, 2);
    // Within reach as it arrives, it delivers.
    let mut run = delivery(0);
    assert_eq!(step(&mut run, 0, 5, true), RunStep::Delivers);
}
