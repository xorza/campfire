use campfire_math::Num;
use campfire_net_core::PositiveTickSpan;

use super::*;
use crate::sync_setup::SyncMargins;

fn half() -> TickSpan {
    TickSpan::try_from(Num::HALF).unwrap()
}

/// The first sample steps whatever its error, an error of 0 too, and leaves the controller
/// synced at the nominal speed; a reset makes the next sample a first one again.
#[test]
fn the_first_sample_after_a_reset_steps() {
    let setup = SyncSetup::default();
    let mut controller = SyncController::default();
    assert!(!controller.is_synced());
    for deficit in [Deficit::Slew, Deficit::Step] {
        assert_eq!(
            controller.correct(&setup, deficit, TickSpan::ZERO),
            SyncAdjustment::Resync
        );
        assert!(controller.is_synced());
        assert_eq!(controller.relative_speed(), 1.0);
        assert_eq!(
            controller.correct(&setup, deficit, TickSpan::ZERO),
            SyncAdjustment::Nominal
        );
        controller.reset();
        assert!(!controller.is_synced());
    }
}

/// With a threshold of 3, two errors ahead then two behind never slew: the flip restarts the
/// run at 1, and a third error behind completes it, 1 + 0.05 × 2 × 2 / 10 = 1.02. A timeline
/// that steps a deficit steps at the first error behind, every time, half a tick within the
/// band as well, where the other runs at its speed; within the band ahead both run at it. A
/// run ahead slows the same in both, to 1 / 1.02, and an error back in the band ends it.
#[test]
fn a_sign_flip_restarts_the_run_and_a_deficit_steps_at_once_or_slews() {
    let setup = SyncSetup::default();
    let mut slews = SyncController::synced();
    for error in [2, 2, -2, -2].map(TickSpan::from) {
        assert_eq!(
            slews.correct(&setup, Deficit::Slew, error),
            SyncAdjustment::Nominal
        );
        assert_eq!(slews.relative_speed(), 1.0);
    }
    assert_eq!(
        slews.correct(&setup, Deficit::Slew, TickSpan::from(-2)),
        SyncAdjustment::SpeedAdjust(1.02)
    );
    assert_eq!(slews.relative_speed(), 1.02);
    let mut steps = SyncController::synced();
    let adjusted =
        [2, 2, -2, -2].map(|error| steps.correct(&setup, Deficit::Step, TickSpan::from(error)));
    assert_eq!(
        adjusted,
        [
            SyncAdjustment::Nominal,
            SyncAdjustment::Nominal,
            SyncAdjustment::Resync,
            SyncAdjustment::Resync
        ]
    );
    let within = |deficit, error| SyncController::synced().correct(&setup, deficit, error);
    assert_eq!(within(Deficit::Step, -half()), SyncAdjustment::Resync);
    assert_eq!(within(Deficit::Slew, -half()), SyncAdjustment::Nominal);
    for deficit in [Deficit::Slew, Deficit::Step] {
        assert_eq!(within(deficit, TickSpan::from(1)), SyncAdjustment::Nominal);
        let mut controller = SyncController::synced();
        let ahead =
            [2, 2, 2].map(|error| controller.correct(&setup, deficit, TickSpan::from(error)));
        assert_eq!(ahead[2], SyncAdjustment::SpeedAdjust(1.0 / 1.02));
        assert_eq!(controller.relative_speed(), 1.0 / 1.02);
        assert_eq!(
            controller.correct(&setup, deficit, TickSpan::from(1)),
            SyncAdjustment::Nominal
        );
        assert_eq!(controller.relative_speed(), 1.0);
    }
}

/// The largest error is in the band and a 2^-24 tick past it steps, on either side; at the
/// largest error the speed is the factor's whole change twice over, 1 + 0.05 × 2, in `f32`
/// as the controller computes it.
#[test]
fn an_error_past_the_largest_steps_and_the_largest_runs_fastest() {
    let setup = SyncSetup::new(SyncMargins::default(), 1, 1.05);
    let largest = TickSpan::from(10);
    let past = largest + TickSpan::try_from(Num::EPSILON).unwrap();
    assert_eq!(
        setup.margins().max_error_margin,
        PositiveTickSpan::from_ticks(10)
    );
    let correct = |error| SyncController::synced().correct(&setup, Deficit::Slew, error);
    let fastest = 1.0 + (1.05_f32 - 1.0) * 2.0;
    assert_eq!(correct(-largest), SyncAdjustment::SpeedAdjust(fastest));
    assert_eq!(correct(largest), SyncAdjustment::SpeedAdjust(1.0 / fastest));
    assert_eq!(correct(past), SyncAdjustment::Resync);
    assert_eq!(correct(-past), SyncAdjustment::Resync);
}
