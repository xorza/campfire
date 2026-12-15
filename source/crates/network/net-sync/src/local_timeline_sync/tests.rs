use core::time::Duration;

use bevy_app::{App, Update};
use campfire_math::Num;
use campfire_net_core::{NetTick, PositiveTickSpan};
use campfire_net_stepper::Stepper;
use campfire_net_stepper::StepperSetup;
use campfire_net_timeline::LocalTimeline;

use super::*;
use crate::fixtures::sync_layer::SyncStack;
use crate::sync_setup::SyncMargins;
use crate::synced_local_timeline::SyncedLocalTimeline;
use crate::timeline_vitals::TimelineSample;

const RATE: TickRate = TickRate::hertz(core::num::NonZeroU32::new(100).unwrap());

/// Localhost: zero RTT, zero jitter.
const LOCALHOST: LinkEstimate = LinkEstimate::new(Duration::ZERO, Duration::ZERO);

fn positive(text: &str) -> PositiveTickSpan {
    PositiveTickSpan::try_from(text.parse::<Num>().unwrap()).unwrap()
}

fn span(text: &str) -> TickSpan {
    TickSpan::try_from(text.parse::<Num>().unwrap()).unwrap()
}

fn instant(text: &str) -> TickInstant {
    TickInstant::try_from(text.parse::<Num>().unwrap()).unwrap()
}

fn tick(tick: u32) -> TickInstant {
    TickInstant::from(NetTick::new(tick))
}

/// The input timeline's setup with these margins and this fixed input delay.
fn setup(margins: SyncMargins, input_delay_ticks: u16) -> InputTimelineSetup {
    InputTimelineSetup::default()
        .with_sync_setup(SyncSetup::from(margins))
        .with_input_delay(InputDelaySetup::fixed_input_delay(input_delay_ticks))
}

#[derive(Debug, Resource, Default)]
struct SyncedParamRuns(u8);

#[test]
fn the_synced_local_timeline_waits_for_its_sync() {
    fn require_synced_timeline(
        timeline: SyncedLocalTimeline<'_, '_>,
        mut runs: ResMut<'_, SyncedParamRuns>,
    ) {
        assert_eq!(timeline.input_delay(), 3);
        runs.0 += 1;
    }

    let mut app = App::new();
    app.init_resource::<LocalTimeline>();
    app.init_resource::<LocalTimelineSync>();
    app.init_resource::<SyncedParamRuns>();
    app.add_systems(Update, require_synced_timeline);

    app.update();
    assert_eq!(app.world().resource::<SyncedParamRuns>().0, 0);

    app.insert_resource(LocalTimelineSync::synced(3));
    app.update();
    assert_eq!(app.world().resource::<SyncedParamRuns>().0, 1);
}

/// At 100 Hz, over a link of 40 ms and 5 ms of jitter: RTT/2 is 2 ticks, 2 jitters and the tail
/// of 1 tick are 2 ticks, and the server's input pipeline and a tick early are 2, so the lead is
/// 6 ticks, whatever the band, which lies ahead of the objective. An input delay of 2 takes 2
/// off, and on localhost with half a tick of tail it leaves half a tick.
#[test]
fn the_local_timeline_leads_by_its_delays_and_two_ticks_less_its_input_delay() {
    let link = LinkEstimate::new(Duration::from_millis(40), Duration::from_millis(5));
    let margins = |error_margin| SyncMargins {
        jitter_multiple: 2,
        jitter_margin: positive("1"),
        error_margin: positive(error_margin),
        ..SyncMargins::default()
    };
    let lead = |error_margin, input_delay| {
        LocalTimelineSync::synced(input_delay).lead(
            &setup(margins(error_margin), input_delay),
            link,
            RATE,
        )
    };
    assert_eq!(lead("0.75", 0), TickSpan::from(6));
    assert_eq!(lead("1", 0), TickSpan::from(6));
    assert_eq!(lead("0.75", 2), TickSpan::from(4));

    // The default has no tail: the 2 ticks alone.
    assert_eq!(
        LocalTimelineSync::default().lead(&InputTimelineSetup::default(), LOCALHOST, RATE),
        TickSpan::from(2)
    );
    // The server reads inputs in `FixedPreUpdate`, after receiving packets in `PreUpdate` and
    // advancing its tick in `FixedFirst`, so an input must target `remote + 1` at least, and the
    // lead keeps one tick more for a stall of every process. With a tail tightened to half a tick
    // and an input delay of 2, the local tick may stand behind `remote + 2`; the input it sends,
    // stamped 2 later, may not.
    let tight = setup(
        SyncMargins {
            jitter_margin: positive("0.5"),
            ..SyncMargins::default()
        },
        2,
    );
    let lead = LocalTimelineSync::synced(2).lead(&tight, LOCALHOST, RATE);
    assert_eq!(lead, span("0.5"));
    assert!(tick(100) + lead + TickSpan::from(2) >= tick(102));
}

/// At 50 Hz a tick is 20 ms, and the default jitter margin adds one tick to the RTT, so the delay
/// covers `⌈(rtt + 20 ms) / 20 ms⌉` ticks within the bounds 2, 3 and 7, and keeps the prediction
/// of that latency, the lead's 2 pipeline ticks, the band's 1 and the heartbeat's within the
/// window of 7 predicted ticks.
#[test]
fn the_input_delay_follows_the_rtt_within_its_bounds() {
    let sync_setup = SyncSetup::default();
    let config_1 = InputDelaySetup::new(2, 3, 7);
    let rate = TickRate::try_from(50).unwrap();
    let delay_past = |setup: InputDelaySetup, rtt, heartbeat| {
        let link = LinkTiming {
            estimate: Some(LinkEstimate::new(rtt, Duration::ZERO)),
            heartbeat,
        };
        setup.input_delay_ticks(link, &sync_setup, rate)
    };
    let delay = |setup, rtt| delay_past(setup, rtt, Duration::ZERO);
    // (10 + 20) / 20 = 1.5, so 2 ticks: the minimum, 2; 1.5 + 3 = 4.5 predicted, in the window.
    assert_eq!(delay(config_1, Duration::from_millis(10)), 2);
    // 80 / 20 = 4 ticks, past the 3 before prediction: the delay stops at 3, and 4 + 3 = 7 ticks
    // predicted less 3 delayed lie in the window.
    assert_eq!(delay(config_1, Duration::from_millis(60)), 3);
    // 220 / 20 = 11 and 320 / 20 = 16 ticks, and 3 more: the delay takes all but the 7 predicted.
    assert_eq!(delay(config_1, Duration::from_millis(200)), 7);
    assert_eq!(delay(config_1, Duration::from_millis(300)), 12);
    // A heartbeat of 100 ms, 5 ticks, is 5 more of them: 11 + 3 + 5 - 7 = 12.
    assert_eq!(
        delay_past(
            config_1,
            Duration::from_millis(200),
            Duration::from_millis(100)
        ),
        12
    );
    // A whole number of ticks is covered by as many, and a millisecond more by one more: with
    // no bound but the latency, (40 + 20) / 20 = 3 and (41 + 20) / 20 = 3.05, so 4.
    let unbounded = InputDelaySetup::new(0, 100, 100);
    assert_eq!(delay(unbounded, Duration::from_millis(40)), 3);
    assert_eq!(delay(unbounded, Duration::from_millis(41)), 4);
    // No estimate counts as an RTT and a jitter of zero: the tail's tick alone.
    let none = LinkTiming {
        estimate: None,
        heartbeat: Duration::ZERO,
    };
    assert_eq!(unbounded.input_delay_ticks(none, &sync_setup, rate), 1);
    // An RTT past `u16::MAX` ticks saturates there, and no prediction covers any of it.
    assert_eq!(
        delay(InputDelaySetup::new(0, 0, 0), Duration::from_secs(10_000)),
        u16::MAX
    );
    // With no delay the default window of 20 holds a round trip of 200 ms past the default
    // heartbeat, 11 + 3 + 5 = 19 ticks, and 260 ms, 14 + 3 + 5 = 22 ticks, takes a delay of 2.
    let window = InputDelaySetup::no_input_delay();
    let heartbeat = Duration::from_millis(100);
    assert_eq!(delay_past(window, Duration::from_millis(200), heartbeat), 0);
    assert_eq!(delay_past(window, Duration::from_millis(260), heartbeat), 2);
}

#[test]
#[should_panic(expected = "the minimum input delay exceeds the maximum before prediction")]
fn an_input_delay_setup_refuses_a_min_above_its_max() {
    InputDelaySetup::new(3, 2, 7);
}

/// The first sample steps to its objective whatever the error, up to whole ticks: 102 from 0,
/// and from half a tick the 101.5 round up to 102, ahead of the objective.
#[test]
fn the_first_sync_of_the_input_timeline_jumps_to_its_objective() {
    let setup = SyncSetup::default();
    let mut sync = LocalTimelineSync::default();
    assert!(!sync.is_synced());
    assert_eq!(sync.sync(&setup, TickInstant::ZERO, tick(102)), Some(102));
    assert!(sync.is_synced());
    assert_eq!(sync.relative_speed(), 1.0);

    let mut from_half = LocalTimelineSync::default();
    assert_eq!(from_half.sync(&setup, instant("0.5"), tick(102)), Some(102));
}

#[test]
fn the_input_timeline_changes_its_speed_after_a_repeated_error() {
    let setup = SyncSetup::new(
        SyncMargins {
            error_margin: positive("0.5"),
            ..SyncMargins::default()
        },
        2,
        1.1,
    );
    let mut sync = LocalTimelineSync::synced(0);
    let objective = tick(103);

    // An error of 104 - 103 = 1 tick is past the 0.5 band ahead, but the first one is not
    // repeated yet.
    assert_eq!(sync.sync(&setup, tick(104), objective), None);
    assert_eq!(sync.relative_speed(), 1.0);
    assert_eq!(sync.sync(&setup, tick(104), objective), None);

    // The adjustment is 1 + (1.1 - 1) * (1 / 10) * 2 = 1.02, and a timeline ahead slows down.
    assert_eq!(sync.relative_speed(), 1.0 / 1.02);
    assert_eq!(sync.correction(false), TimelineCorrection::Slew);
    assert_eq!(sync.correction(true), TimelineCorrection::Step);

    // Back inside the band, 103.25 is a quarter of a tick ahead: the speed is exactly nominal
    // again.
    assert_eq!(sync.sync(&setup, instant("103.25"), objective), None);
    assert_eq!(sync.relative_speed(), 1.0);
    assert_eq!(sync.correction(false), TimelineCorrection::None);
    // A quarter of a tick behind, inside what a band about the objective would keep, it steps
    // up to its objective: 0.25 ticks, rounded up to 1.
    assert_eq!(sync.sync(&setup, instant("102.75"), objective), Some(1));
    // Past the largest error ahead, 10 ticks, it steps back: 10.5 ticks, up to -10.
    assert_eq!(sync.sync(&setup, instant("113.5"), objective), Some(-10));
}

/// The loopback link, with no heartbeat.
const fn localhost() -> LinkTiming {
    LinkTiming {
        estimate: Some(LOCALHOST),
        heartbeat: Duration::ZERO,
    }
}

/// A resync applies the delay the link calls for in the same step as its objective: at the
/// applied delay 0 the objective is 103, so at the link's delay 2 it is 101, and from 0.5 the
/// shift of 100.5 is rounded up to 101, ahead of the objective. A sample that only slews keeps
/// the applied delay, and a reset clears both.
#[test]
fn a_resync_applies_the_link_input_delay_with_its_objective() {
    let input_setup = setup(SyncMargins::default(), 2);
    let sync_setup = SyncSetup::default();
    let mut sync = LocalTimelineSync::default();
    sync.set_link_input_delay(&input_setup, localhost(), RATE);
    assert_eq!(sync.input_delay(), 0);

    assert_eq!(sync.sync(&sync_setup, instant("0.5"), tick(103)), Some(101));
    assert_eq!(sync.input_delay(), 2);

    let wider = setup(SyncMargins::default(), 5);
    sync.set_link_input_delay(&wider, localhost(), RATE);
    assert_eq!(sync.sync(&sync_setup, tick(101), tick(101)), None);
    assert_eq!(sync.input_delay(), 2);
    // A tick behind steps: the objective at the delay of 5 is 3 earlier, 98, 2 behind the timeline.
    assert_eq!(sync.sync(&sync_setup, tick(100), tick(101)), Some(-2));
    assert_eq!(sync.input_delay(), 5);

    sync.reset();
    assert_eq!(sync.input_delay(), 0);
    assert!(!sync.is_synced());
    assert_eq!(sync.sync(&sync_setup, TickInstant::ZERO, tick(7)), Some(7));
    assert_eq!(sync.input_delay(), 0);
}

#[test]
fn a_change_of_the_input_delay_setup_computes_the_delay_again() {
    let mut stepper = Stepper::new(SyncStack::default(), StepperSetup::single());
    stepper.client_world_mut(0).insert_resource(
        InputTimelineSetup::default().with_input_delay(InputDelaySetup::fixed_input_delay(3)),
    );

    stepper.frame_step(1);

    let local_sync = stepper.client_world(0).resource::<LocalTimelineSync>();
    assert_eq!(local_sync.input_delay(), 3);
}

/// At 100 Hz a tick is 10 ms: a lead of 2.5 ticks is 25 ms and one behind the server's present
/// none, an error of half a tick behind 5 ms and of a quarter ahead 2.5 ms; a step and a slew
/// count once each, and the next window holds nothing.
#[test]
fn a_sync_records_its_lead_its_error_and_its_correction() {
    let mut sync = LocalTimelineSync::default();
    for (lead, error, correction) in [
        ("2.5", "-0.5", TimelineCorrection::Step),
        ("-1", "0.25", TimelineCorrection::Slew),
        ("1", "0", TimelineCorrection::None),
    ] {
        let sample = TimelineSample {
            lead: span(lead),
            error: span(error),
            correction,
        };
        sync.vitals.record(sample, RATE);
    }
    let vitals = sync.take_vitals(SampleWindow::Second);
    let lead = vitals.lead_ns.unwrap();
    let error = vitals.error_ns.unwrap();
    assert_eq!((lead.count.get(), lead.max), (3, 25_000_000));
    assert_eq!((error.count.get(), error.max), (3, 5_000_000));
    assert_eq!((vitals.steps, vitals.slews), (1, 1));
    assert_eq!(
        sync.take_vitals(SampleWindow::Second),
        TimelineSection::default()
    );
}
