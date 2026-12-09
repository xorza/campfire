use core::num::NonZeroU32;

use campfire_math::Num;

use super::*;

/// At 100 Hz, 4 jitters of 5 ms are 2 ticks, and the tail of 1 tick makes 3; a multiple of 0
/// leaves the tail, and a tail past the largest span saturates there.
#[test]
fn the_jitter_margin_is_its_multiple_of_the_jitter_and_its_tail() {
    let rate = TickRate::hertz(NonZeroU32::new(100).unwrap());
    let jitter = Duration::from_millis(5);
    assert_eq!(
        SyncSetup::default().jitter_margin_span(jitter, rate),
        TickSpan::from(3)
    );
    let tail_alone = SyncSetup::from(SyncMargins {
        jitter_multiple: 0,
        ..SyncMargins::default()
    });
    assert_eq!(
        tail_alone.jitter_margin_span(jitter, rate),
        TickSpan::from(1)
    );
    let half = SyncSetup::from(SyncMargins {
        jitter_multiple: 1,
        jitter_margin: PositiveTickSpan::try_from(Num::HALF).unwrap(),
        ..SyncMargins::default()
    });
    assert_eq!(
        half.jitter_margin_span(jitter, rate),
        TickSpan::try_from(Num::ONE).unwrap()
    );
    let past = SyncSetup::from(SyncMargins {
        jitter_margin: PositiveTickSpan::from_ticks(u32::MAX),
        ..SyncMargins::default()
    });
    assert_eq!(past.jitter_margin_span(jitter, rate), TickSpan::MAX);
}

fn with_factor(speedup_factor: f32) -> SyncSetup {
    SyncSetup::new(SyncMargins::default(), 3, speedup_factor)
}

#[test]
#[should_panic(expected = "the speedup factor is not above 1")]
fn a_sync_setup_refuses_a_factor_of_one() {
    with_factor(1.0);
}

/// The factor at which the speed of a timeline at its largest error ahead is 1 / 0.
#[test]
#[should_panic(expected = "the speedup factor is not above 1")]
fn a_sync_setup_refuses_a_factor_of_a_half() {
    with_factor(0.5);
}

#[test]
#[should_panic(expected = "the speedup factor is not finite")]
fn a_sync_setup_refuses_a_factor_that_is_no_number() {
    with_factor(f32::NAN);
}

#[test]
#[should_panic(expected = "the speedup factor is not finite")]
fn a_sync_setup_refuses_an_infinite_factor() {
    with_factor(f32::INFINITY);
}

/// An error margin equal to the largest error is kept, and one a 2^-24 tick past it refused.
#[test]
#[should_panic(expected = "the error margin is past the largest error")]
fn a_sync_setup_refuses_an_error_margin_past_its_largest_error() {
    let largest = PositiveTickSpan::from_ticks(2);
    let equal = SyncSetup::from(SyncMargins {
        error_margin: largest,
        max_error_margin: largest,
        ..SyncMargins::default()
    });
    assert_eq!(equal.margins().error_margin, largest);
    let past = Num::from_bits(largest.value().to_bits() + 1);
    let _ = SyncSetup::from(SyncMargins {
        error_margin: PositiveTickSpan::try_from(past).unwrap(),
        max_error_margin: largest,
        ..SyncMargins::default()
    });
}
