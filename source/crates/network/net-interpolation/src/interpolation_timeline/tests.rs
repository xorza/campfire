use core::num::NonZeroU32;

use campfire_math::{Num, TickRate};
use campfire_net_core::{NetTick, PositiveTickSpan};
use campfire_net_sync::{LinkEstimate, RemoteTimeline, SyncMargins};

use super::*;
use crate::interpolation_setup::InterpolationSetup;

const RATE: TickRate = TickRate::hertz(NonZeroU32::new(100).unwrap());

fn tick(tick: u32) -> TickInstant {
    TickInstant::from(NetTick::new(tick))
}

fn instant(text: &str) -> TickInstant {
    TickInstant::try_from(text.parse::<Num>().unwrap()).unwrap()
}

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// A controller reset keeps the cursor at tick 7 and the send interval; a link reset clears
/// both.
#[test]
fn a_reset_keeps_the_cursor_and_a_link_reset_clears_it() {
    let setup = SyncSetup::default();
    let mut timeline = InterpolationTimeline::default();
    assert_eq!(timeline.remote_send_interval(), None);
    timeline.set_remote_send_interval(ms(50));
    timeline.sync(&setup, tick(7));
    assert!(timeline.is_synced());
    assert_eq!(timeline.now(), tick(7));

    timeline.reset();
    assert!(!timeline.is_synced());
    assert_eq!(timeline.relative_speed(), 1.0);
    assert_eq!(timeline.now(), tick(7));
    assert_eq!(timeline.remote_send_interval(), Some(ms(50)));

    timeline.sync(&setup, tick(7));
    timeline.reset_link();
    assert!(!timeline.is_synced());
    assert_eq!(timeline.now(), TickInstant::default());
    assert_eq!(timeline.remote_send_interval(), None);
}

/// The first sample moves the timeline to its objective. With a change of speed at the first
/// error and a factor of 2, an error of 2.5 ticks on either side of the objective slews and
/// leaves the cursor: 1 + 1 × 2 × 2.5 / 10 = 1.5 behind, 1 / 1.5 ahead; a tick is in the band, at
/// speed 1; and half a tick past the largest error, 10 ticks, moves the cursor to the objective
/// on either side, at speed 1.
#[test]
fn the_timeline_slews_on_either_side_and_steps_past_its_largest_error() {
    let setup = SyncSetup::new(SyncMargins::default(), 1, 2.0);
    let objective = tick(97);
    let mut timeline = InterpolationTimeline::at(tick(3));
    timeline.sync(&setup, objective);
    assert_eq!(timeline.now(), objective);
    assert_eq!(timeline.relative_speed(), 1.0);

    for (now, speed) in [("94.5", 1.5), ("99.5", 1.0 / 1.5), ("98", 1.0), ("96", 1.0)] {
        timeline.set_now(instant(now));
        timeline.sync(&setup, objective);
        assert_eq!(timeline.now(), instant(now));
        assert_eq!(timeline.relative_speed(), speed, "at {now}");
    }
    for now in ["107.5", "86.5"] {
        timeline.set_now(instant("94.5"));
        timeline.sync(&setup, objective);
        assert_eq!(timeline.relative_speed(), 1.5);
        timeline.set_now(instant(now));
        timeline.sync(&setup, objective);
        assert_eq!(timeline.now(), objective);
        assert_eq!(timeline.relative_speed(), 1.0);
    }
}

/// The timeline's advance moves the cursor by a span, fractions kept.
#[test]
fn the_timeline_advances_by_a_span() {
    let mut timeline = InterpolationTimeline::at(tick(7));
    timeline.advance(TickSpan::try_from(Num::HALF).unwrap());
    timeline.advance(TickSpan::from(2));
    assert_eq!(timeline.now(), instant("9.5"));
}

/// The interval the tests' sender replicates at: 4 ticks.
const SEND_INTERVAL: Duration = Duration::from_millis(40);

/// The objective as the sync computes it over a link of no jitter, from an estimate of the
/// remote's present: the newest state the client can hold less the lag.
fn objective(setup: &InterpolationSetup, present: TickInstant, rtt: Duration) -> TickInstant {
    let link = LinkEstimate::new(rtt, Duration::ZERO);
    RemoteTimeline::at(present).newest_data(link, RATE)
        - setup.lag(SEND_INTERVAL, Duration::ZERO, RATE)
}

/// At 100 Hz with a send interval of 40 ms, the default lags 2 × 4 ticks and the tail of 1 tick
/// behind the newest state, which is the remote's present at no latency, 5 ticks behind it at a
/// round trip of 100 ms and 10 at 200 ms: 91, 86 and 81 from a present of 100.
#[test]
fn the_objective_trails_the_newest_state_by_the_lag() {
    let setup = InterpolationSetup::default();
    let at = |rtt_ms| objective(&setup, tick(100), ms(rtt_ms));
    assert_eq!(at(0), tick(91));
    assert_eq!(at(100), tick(86));
    assert_eq!(at(200), tick(81));
}

/// Quarters of a tick, the step of the model's frames.
const QUARTERS: u32 = 4;

fn quarters(count: u32) -> TickInstant {
    tick(0)
        + TickSpan::from(i32::try_from(count).unwrap())
            .mul_ratio(1, NonZeroU32::new(QUARTERS).unwrap())
}

/// The frames, of 320 a quarter of a tick apart, at which a history sampled at the objective
/// holds no state at or past it. The sender sends a state each 4 ticks, a state takes half the
/// round trip to arrive, and of each `kept` states in a row the link delivers the first.
fn dry_frames(setup: &InterpolationSetup, rtt_ms: u64, kept: u32) -> usize {
    let latency = u32::try_from(rtt_ms / 2 / 10).unwrap() * QUARTERS;
    let states_apart = 4 * QUARTERS * kept;
    (0..320)
        .filter(|frame| {
            // The remote's instant whose states have arrived, from a state's send on.
            let arrived = 384 + frame;
            let newest = arrived / states_apart * states_apart;
            quarters(newest) < objective(setup, quarters(arrived + latency), ms(rtt_ms))
        })
        .count()
}

/// A history sampled at the objective holds a state at or past it at every frame, whatever the
/// link's latency: round trips of 0, 100 and 200 ms. With every other state lost the states are
/// 8 ticks apart, and the default's two intervals still reach the newest one, where a ratio of
/// 1.2 with no tail, a lag of 4.8 ticks, runs dry whenever the newest state is older: at the 12
/// frames of each 32 where it is 5 to 7.75 ticks old, 10 times over.
#[test]
fn a_history_sampled_at_the_objective_finds_a_successor() {
    let default = InterpolationSetup::default();
    for rtt_ms in [0, 100, 200] {
        assert_eq!(dry_frames(&default, rtt_ms, 1), 0, "at {rtt_ms} ms");
        assert_eq!(dry_frames(&default, rtt_ms, 2), 0, "at {rtt_ms} ms, lossy");
    }
    let no_tail = SyncSetup::from(SyncMargins {
        jitter_margin: PositiveTickSpan::from_ticks(0),
        ..SyncMargins::default()
    });
    let narrow = InterpolationSetup::new(ms(5), 1.2, no_tail);
    for rtt_ms in [0, 100, 200] {
        assert_eq!(dry_frames(&narrow, rtt_ms, 1), 0, "at {rtt_ms} ms");
        assert_eq!(dry_frames(&narrow, rtt_ms, 2), 120, "at {rtt_ms} ms, lossy");
    }
}
