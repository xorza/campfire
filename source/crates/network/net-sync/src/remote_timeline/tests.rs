use campfire_math::Num;
use campfire_net_connection::RemoteId;
use campfire_net_core::{Instant, Overstep, PeerId};

use super::*;

const RATE: TickRate = TickRate::hertz(NonZeroU32::new(100).unwrap());

fn span(text: &str) -> TickSpan {
    TickSpan::try_from(text.parse::<Num>().unwrap()).unwrap()
}

fn instant(text: &str) -> TickInstant {
    TickInstant::try_from(text.parse::<Num>().unwrap()).unwrap()
}

fn tick(tick: u32) -> TickInstant {
    TickInstant::from(NetTick::new(tick))
}

/// A 20 ms round trip is a 1-tick delay: the remote is one tick past the instant its packet
/// carried.
fn link(jitter: Duration) -> LinkEstimate {
    LinkEstimate::new(Duration::from_millis(20), jitter)
}

/// A timeline whose first packet carried tick 100 over [`link`]: its estimate is 101.
fn started(setup: RemoteTimelineSetup, jitter: Duration) -> RemoteTimeline {
    let mut timeline = RemoteTimeline::new(setup);
    assert_eq!(
        timeline.update(tick(100), link(jitter), RATE),
        Some(RemoteCorrection::First)
    );
    timeline
}

/// Over the denominator of 450_000_000, 1/10 is 45_000_000 and 1/50 is 9_000_000: each holds
/// past its bound, 5.5 ms gives their mean, 27_000_000, and each nanosecond past 1 ms takes
/// 5 - 1 = 4 off the numerator, so 1.5 ms gives 43_000_000.
#[test]
fn ema_gain_follows_the_jitter_band() {
    let gain = |micros| ema_gain(Duration::from_micros(micros));
    assert_eq!(gain(500), 45_000_000);
    assert_eq!(gain(1_000), 45_000_000);
    assert_eq!(gain(10_000), 9_000_000);
    assert_eq!(gain(20_000), 9_000_000);
    assert_eq!(gain(5_500), 27_000_000);
    assert_eq!(gain(1_500), 43_000_000);
    assert_eq!(ema_gain(Duration::from_nanos(1_000_001)), 45_000_000 - 4);
}

/// The first sample starts the estimate at 100 + 1; an older instant then changes nothing, and
/// a tick past 2^31 estimates as exactly as a small one.
#[test]
fn the_first_update_starts_the_estimate_and_an_older_instant_is_ignored() {
    let mut timeline = RemoteTimeline::default();
    assert_eq!(timeline.last_received_tick(), None);
    assert!(!timeline.has_received_packet());
    assert_eq!(
        timeline.update(tick(100), link(Duration::ZERO), RATE),
        Some(RemoteCorrection::First)
    );
    assert_eq!(timeline.last_received_tick(), Some(NetTick::new(100)));
    assert_eq!(timeline.current_estimate(), tick(101));
    assert!(timeline.has_received_packet());

    assert_eq!(timeline.update(tick(99), link(Duration::ZERO), RATE), None);
    assert_eq!(timeline.last_received_tick(), Some(NetTick::new(100)));
    assert_eq!(timeline.current_estimate(), tick(101));

    // A packet sent half a tick past tick 100 estimates the remote half a tick later: 101.5.
    let mut halfway = RemoteTimeline::default();
    let sent = TickInstant::from_tick_and_overstep(NetTick::new(100), Overstep::from_u8(128));
    halfway.update(sent, link(Duration::ZERO), RATE);
    assert_eq!(halfway.current_estimate(), instant("101.5"));
    assert_eq!(halfway.last_received_tick(), Some(NetTick::new(100)));

    let mut late = RemoteTimeline::default();
    late.update(tick(3_000_000_000), link(Duration::ZERO), RATE);
    assert_eq!(late.current_estimate(), tick(3_000_000_001));
}

/// A sample within the threshold moves the estimate by the jitter's gain of its distance: the
/// estimate is at 101, so 101 + 1 is 1 tick away. The gain is 1/10 at 1 ms or less; 1/50 at 10 ms
/// or more; and at 5.5 ms, halfway, (5 · 4.5 + 4.5) / (50 · 9) = 0.06. A second sample at the
/// same instant moves it by the gain of the rest: 0.1 + 0.9 / 10 = 0.19. Each rounds to the
/// nearest 2^-24 tick, as its literal does.
#[test]
fn a_sample_near_the_estimate_moves_it_by_the_jitter_s_gain() {
    let slewed = |jitter, updates| {
        let mut timeline = started(RemoteTimelineSetup::default(), jitter);
        for _ in 0..updates {
            assert_eq!(
                timeline.update(tick(101), link(jitter), RATE),
                Some(RemoteCorrection::Slewed)
            );
        }
        timeline.current_estimate() - tick(101)
    };
    assert_eq!(slewed(Duration::ZERO, 1), span("0.1"));
    assert_eq!(slewed(Duration::from_millis(1), 1), span("0.1"));
    assert_eq!(slewed(Duration::from_micros(5_500), 1), span("0.06"));
    assert_eq!(slewed(Duration::from_millis(10), 1), span("0.02"));
    assert_eq!(slewed(Duration::from_secs(1), 1), span("0.02"));
    assert_eq!(slewed(Duration::ZERO, 2), span("0.19"));
}

/// A sample past the step of 2 ticks moves the estimate to it, and one at 2 ticks is a slew, on
/// either side: from 101, the packet of 102 samples 103, 2 away, and a 2^-24 tick more steps. A
/// step of 5 ticks slews what the default steps, and a jump of 30 ticks is one step, after which
/// the next sample is near.
#[test]
fn a_sample_past_the_step_moves_the_estimate_to_it() {
    let no_jitter = link(Duration::ZERO);
    let default = || started(RemoteTimelineSetup::default(), Duration::ZERO);

    let mut at_the_step = default();
    assert_eq!(
        at_the_step.update(tick(102), no_jitter, RATE),
        Some(RemoteCorrection::Slewed)
    );
    assert_eq!(at_the_step.current_estimate(), instant("101.2"));

    let just_past = TickInstant::try_from(Num::from_bits(Num::int(102).to_bits() + 1)).unwrap();
    let step = TickSpan::try_from(Num::from_bits(Num::int(2).to_bits() + 1)).unwrap();
    let mut past_the_step = default();
    assert_eq!(
        past_the_step.update(just_past, no_jitter, RATE),
        Some(RemoteCorrection::Stepped(step))
    );
    assert_eq!(
        past_the_step.current_estimate(),
        tick(103) + (step - TickSpan::from(2))
    );

    let mut wide = started(
        RemoteTimelineSetup {
            step: PositiveTickSpan::from_ticks(5),
        },
        Duration::ZERO,
    );
    assert_eq!(
        wide.update(tick(105), no_jitter, RATE),
        Some(RemoteCorrection::Slewed)
    );
    assert_eq!(wide.current_estimate(), instant("101.5"));
    assert_eq!(
        wide.update(tick(107), no_jitter, RATE),
        Some(RemoteCorrection::Stepped(span("6.5")))
    );
    assert_eq!(wide.current_estimate(), tick(108));

    let mut jumped = default();
    assert_eq!(
        jumped.update(tick(130), no_jitter, RATE),
        Some(RemoteCorrection::Stepped(TickSpan::from(30)))
    );
    assert_eq!(jumped.current_estimate(), tick(131));
    assert_eq!(
        jumped.update(tick(131), no_jitter, RATE),
        Some(RemoteCorrection::Slewed)
    );
    assert_eq!(jumped.current_estimate(), instant("131.1"));
}

/// Four jitters past the step are the threshold: at a jitter of 10 ms, 4 ticks, samples 3 and 4
/// ticks from the estimate are noise, which no jitter steps at, and one of 5 ticks steps. Three
/// jitters are 3 ticks: 101 to 104, then 104 back to 101.06 + 6 less 3.06.
#[test]
fn samples_that_scatter_within_four_jitters_step_nothing() {
    let jitter = Duration::from_millis(10);
    let mut noisy = started(RemoteTimelineSetup::default(), jitter);
    assert_eq!(
        noisy.update(tick(103), link(jitter), RATE),
        Some(RemoteCorrection::Slewed)
    );
    // 3 ticks at a gain of 1/50.
    assert_eq!(noisy.current_estimate(), instant("101.06"));
    let mut world = World::new();
    world.insert_resource(Clock::frame_at(Instant::ZERO, Duration::from_millis(60)));
    world.insert_resource(TimelineRate(RATE));
    let link_entity = world.spawn((noisy, Linked)).id();
    world.run_system_cached(RemoteTimeline::advance).unwrap();
    let mut noisy = world.get_mut::<RemoteTimeline>(link_entity).unwrap();
    assert_eq!(noisy.current_estimate(), instant("107.06"));
    // The same packet again samples 104, 3.06 ticks behind the estimate.
    assert_eq!(
        noisy.update(tick(103), link(jitter), RATE),
        Some(RemoteCorrection::Slewed)
    );
    assert_eq!(
        noisy.current_estimate(),
        instant("107.06") - span("3.06").mul_ratio(1, NonZeroU32::new(50).unwrap())
    );

    let mut at_four = started(RemoteTimelineSetup::default(), jitter);
    assert_eq!(
        at_four.update(tick(104), link(jitter), RATE),
        Some(RemoteCorrection::Slewed)
    );
    let mut past_four = started(RemoteTimelineSetup::default(), jitter);
    assert_eq!(
        past_four.update(tick(105), link(jitter), RATE),
        Some(RemoteCorrection::Stepped(TickSpan::from(5)))
    );
    let mut calm = started(RemoteTimelineSetup::default(), Duration::ZERO);
    assert_eq!(
        calm.update(tick(103), link(Duration::ZERO), RATE),
        Some(RemoteCorrection::Stepped(TickSpan::from(3)))
    );
}

/// A remote that stands, as a paused match's server does, keeps the estimate within the step of
/// it: each frame of one tick takes the estimate a tick on, and the packet samples 101 again.
/// From 101 the estimate goes to 102 and slews to 101.9, to 102.9 and slews to 102.71, then to
/// 103.71, 2.71 past the sample, and steps back to 101: 6 steps in 20 frames, where the slew
/// alone would stand 9 ticks ahead.
#[test]
fn a_remote_that_stands_keeps_the_estimate_within_the_step() {
    let mut world = World::new();
    world.insert_resource(Clock::frame_at(Instant::ZERO, Duration::from_millis(10)));
    world.insert_resource(TimelineRate(RATE));
    let timeline = started(RemoteTimelineSetup::default(), Duration::ZERO);
    let link_entity = world.spawn((timeline, Linked)).id();
    let mut corrections = vec![];
    for _ in 0..20 {
        world.run_system_cached(RemoteTimeline::advance).unwrap();
        let mut timeline = world.get_mut::<RemoteTimeline>(link_entity).unwrap();
        let correction = timeline
            .update(tick(100), link(Duration::ZERO), RATE)
            .unwrap();
        let ahead = timeline.current_estimate() - tick(101);
        assert!(!ahead.is_negative());
        assert!(ahead.unsigned_abs() <= PositiveTickSpan::from_ticks(2));
        if matches!(correction, RemoteCorrection::Stepped(_)) {
            assert_eq!(timeline.current_estimate(), tick(101));
        }
        corrections.push(correction);
    }
    let stepped = RemoteCorrection::Stepped(tick(101) - instant("103.71"));
    let (cycles, rest) = corrections.as_chunks::<3>();
    assert_eq!((cycles.len(), rest.len()), (6, 2));
    for cycle in cycles {
        assert_eq!(
            cycle,
            &[RemoteCorrection::Slewed, RemoteCorrection::Slewed, stepped]
        );
    }
}

/// The newest state a peer can hold left the remote one latency ago: from an estimate of 101,
/// that is 101 at no latency, 100 at a round trip of 20 ms, 96 at 100 ms and 91 at 200 ms.
#[test]
fn the_newest_data_is_one_latency_behind_the_estimate() {
    let timeline = started(RemoteTimelineSetup::default(), Duration::ZERO);
    let newest = |rtt_ms| {
        timeline.newest_data(
            LinkEstimate::new(Duration::from_millis(rtt_ms), Duration::ZERO),
            RATE,
        )
    };
    assert_eq!(newest(0), tick(101));
    assert_eq!(newest(20), tick(100));
    assert_eq!(newest(100), tick(96));
    assert_eq!(newest(200), tick(91));
}

/// A connection starts the estimate again with its setup: the next packet is a first one, and a
/// sample 3 ticks from it still slews under the step of 5.
#[test]
fn a_connection_resets_the_estimate_and_keeps_its_setup() {
    let mut world = World::new();
    world.add_observer(RemoteTimeline::handle_connect);
    let timeline = started(
        RemoteTimelineSetup {
            step: PositiveTickSpan::from_ticks(5),
        },
        Duration::ZERO,
    );
    let entity = world.spawn((timeline, RemoteId(PeerId::Server))).id();
    world.entity_mut(entity).insert(Connected);
    let mut timeline = world.get_mut::<RemoteTimeline>(entity).unwrap();
    assert_eq!(timeline.last_received_tick(), None);
    assert!(!timeline.has_received_packet());
    assert_eq!(
        timeline.update(tick(50), link(Duration::ZERO), RATE),
        Some(RemoteCorrection::First)
    );
    assert_eq!(timeline.current_estimate(), tick(51));
    assert_eq!(
        timeline.update(tick(53), link(Duration::ZERO), RATE),
        Some(RemoteCorrection::Slewed)
    );
}

/// The end of a frame clears the frame's packet from a linked timeline.
#[test]
fn the_frame_s_packet_is_cleared_at_its_end() {
    let mut world = World::new();
    let timeline = started(RemoteTimelineSetup::default(), Duration::ZERO);
    let entity = world.spawn((timeline, Linked)).id();
    world
        .run_system_cached(RemoteTimeline::reset_received_packet)
        .unwrap();
    let timeline = world.get::<RemoteTimeline>(entity).unwrap();
    assert!(!timeline.has_received_packet());
    assert_eq!(timeline.last_received_tick(), Some(NetTick::new(100)));
}
