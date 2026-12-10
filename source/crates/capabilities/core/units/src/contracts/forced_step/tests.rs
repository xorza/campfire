use std::num::NonZeroU32;

use campfire_codec::{Binary, BinaryError};
use campfire_sim::StableId;

use crate::contracts::forced_move::{DashTo, ForcedMove};

use super::*;

#[test]
fn a_forced_step_lies_above_none_to_twice_the_bound() {
    // 2 × 2²⁰ m is the longest; a bit is the shortest.
    let most = Num::int(2 * (1 << 20));
    let past = Num::from_bits(most.to_bits() + 1);
    for (step, holds) in [
        (Num::ZERO, false),
        (-Num::ONE, false),
        (Num::EPSILON, true),
        (most, true),
        (past, false),
    ] {
        assert_eq!(
            ForcedStep::new(step).map(ForcedStep::get),
            holds.then_some(step)
        );
        let decoded = Binary::decode::<ForcedStep>(&Binary::encode(&step));
        match ForcedStep::new(step) {
            Some(step) => assert_eq!(decoded.ok(), Some(step)),
            None => assert_eq!(decoded.err(), Some(BinaryError::REFUSED)),
        }
    }
}

#[test]
fn a_speed_is_a_step_at_the_rate_or_none() {
    let rate = |hz| MatchRate::new(NonZeroU32::new(hz).unwrap());
    // 15 m a second at 30 ticks a second is half a meter a tick; at 60, a quarter.
    let step = |speed, hz| ForcedStep::of_speed(speed, rate(hz)).map(ForcedStep::get);
    assert_eq!(step(Num::int(15), 30), Some(Num::HALF));
    assert_eq!(step(Num::int(15), 60), Some(Num::QUARTER));
    // No speed, one backwards, and one of half a bit a tick, which rounds to the even 0, are
    // no step; one and a half bits a tick round to the even 2.
    assert_eq!(step(Num::ZERO, 30), None);
    assert_eq!(step(Num::int(-3), 30), None);
    assert_eq!(step(Num::EPSILON, 2), None);
    assert_eq!(step(Num::from_bits(3), 2), Some(Num::from_bits(2)));
    // 2²⁶ m a second at 30 ticks a second is past 2²¹ m a tick.
    assert_eq!(step(Num::int(1 << 26), 30), None);
    assert_eq!(step(Num::int(1 << 21), 1), Some(Num::int(1 << 21)));
}

#[test]
fn a_step_speeds_up_to_its_most() {
    let step = |bits| ForcedStep::new(Num::from_bits(bits)).unwrap();
    assert_eq!(step(3).sped_up(step(2), step(10)), step(5));
    assert_eq!(step(9).sped_up(step(2), step(10)), step(10));
    // Two of the longest sum past the bound, and stop at the most.
    let most = ForcedStep::new(Num::int(1 << 21)).unwrap();
    assert_eq!(most.sped_up(most, most), most);
}

/// A forced move's bytes, with a step of any number.
#[derive(Serialize)]
enum AnyStep {
    Dash {
        to: DashTo,
        step: Num,
    },
    Exit {
        to: Vec3,
        step: Num,
        through: StableId,
    },
}

#[test]
fn a_forced_move_of_no_step_fails_to_decode() {
    // A snapshot's dash and exit of a step of none never end, and one past twice the bound
    // passes a number: each is refused as its bytes are read, and a step of a bit is read.
    let to = Vec3::from((5, 0, 0));
    let through = StableId::MATCH;
    let past = Num::from_bits(2 * Vec3::BOUND.to_bits() + 1);
    for (step, holds) in [
        (Num::ZERO, false),
        (-Num::EPSILON, false),
        (past, false),
        (Num::EPSILON, true),
    ] {
        let dash = AnyStep::Dash {
            to: DashTo::Point(to),
            step,
        };
        let exit = AnyStep::Exit { to, step, through };
        let decoded = |any: &AnyStep| Binary::decode::<ForcedMove>(&Binary::encode(any));
        let forced = ForcedStep::new(step);
        assert_eq!(forced.is_some(), holds);
        match forced {
            Some(step) => {
                let to = DashTo::Point(to);
                assert_eq!(decoded(&dash).ok(), Some(ForcedMove::Dash { to, step }));
            }
            None => assert_eq!(decoded(&dash).err(), Some(BinaryError::REFUSED)),
        }
        match forced {
            Some(step) => {
                let read = ForcedMove::Exit { to, step, through };
                assert_eq!(decoded(&exit).ok(), Some(read));
            }
            None => assert_eq!(decoded(&exit).err(), Some(BinaryError::REFUSED)),
        }
    }
}
