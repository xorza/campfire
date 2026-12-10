use core::num::NonZeroU32;

use campfire_math::Num;
use campfire_net_sync::SyncMargins;

use super::*;

const RATE: TickRate = TickRate::hertz(NonZeroU32::new(100).unwrap());

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// At 100 Hz the default delays two send intervals: 8 ticks for 40 ms. An interval under a
/// tick, the zero of a sender that replicates each frame too, counts as one tick, so 2 ticks;
/// a ratio of 0 leaves the least delay, 20 ms, and a least delay past the ratio's wins.
#[test]
fn the_delay_is_the_ratio_of_the_send_interval_of_a_tick_at_least() {
    let default = InterpolationSetup::default();
    assert_eq!(default.delay(ms(40), RATE), TickSpan::from(8));
    assert_eq!(default.delay(Duration::ZERO, RATE), TickSpan::from(2));
    assert_eq!(default.delay(ms(4), RATE), TickSpan::from(2));
    assert_eq!(default.delay(ms(10), RATE), TickSpan::from(2));
    let half_more = InterpolationSetup::new(ms(5), 1.5, SyncSetup::default());
    assert_eq!(half_more.delay(ms(40), RATE), TickSpan::from(6));
    let least = InterpolationSetup::new(ms(20), 0.0, SyncSetup::default());
    assert_eq!(least.delay(ms(40), RATE), TickSpan::from(2));
    let floor = InterpolationSetup::new(ms(100), 2.0, SyncSetup::default());
    assert_eq!(floor.delay(ms(40), RATE), TickSpan::from(10));
    assert_eq!(floor.delay(ms(60), RATE), TickSpan::from(12));
    let huge = InterpolationSetup::new(ms(5), f32::MAX, SyncSetup::default());
    assert_eq!(huge.delay(Duration::MAX, RATE), TickSpan::MAX);
}

/// The lag adds the sync's jitter margin: 4 jitters of 5 ms, 2 ticks, and the tail of 1 tick
/// on the 8 ticks of two 40 ms intervals; with no jitter, 9; and half a tick of tail alone
/// makes 8.5.
#[test]
fn the_lag_is_the_delay_and_the_jitter_margin() {
    let default = InterpolationSetup::default();
    assert_eq!(default.lag(ms(40), ms(5), RATE), TickSpan::from(11));
    assert_eq!(default.lag(ms(40), Duration::ZERO, RATE), TickSpan::from(9));
    let half_tail = InterpolationSetup::new(
        ms(5),
        2.0,
        SyncSetup::from(SyncMargins {
            jitter_margin: Num::HALF.try_into().unwrap(),
            ..SyncMargins::default()
        }),
    );
    assert_eq!(
        half_tail.lag(ms(40), Duration::ZERO, RATE),
        TickSpan::try_from("8.5".parse::<Num>().unwrap()).unwrap()
    );
}

#[test]
#[should_panic(expected = "the send interval ratio is negative")]
fn an_interpolation_setup_refuses_a_negative_ratio() {
    InterpolationSetup::new(ms(5), -0.5, SyncSetup::default());
}

#[test]
#[should_panic(expected = "the send interval ratio is not finite")]
fn an_interpolation_setup_refuses_a_ratio_that_is_no_number() {
    InterpolationSetup::new(ms(5), f32::NAN, SyncSetup::default());
}

#[test]
#[should_panic(expected = "the send interval ratio is not finite")]
fn an_interpolation_setup_refuses_an_infinite_ratio() {
    InterpolationSetup::new(ms(5), f32::INFINITY, SyncSetup::default());
}
