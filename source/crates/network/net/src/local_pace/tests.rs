use std::num::NonZeroU32;

use campfire_host::PaceSpeed;
use campfire_net_timeline::TimelineRate;
use campfire_net_timeline::internals::TestTimelinePlugins;

use super::*;

#[test]
fn a_frames_bound_is_nine_ticks_of_the_clocks_rate_at_every_speed() {
    // At 30 ticks a second a tick is 33,333,333 ns, and a frame's 9 are 299,999,997 ns.
    let rate = TickRate::hertz(NonZeroU32::new(30).unwrap());
    assert_eq!(frame_most(rate), Duration::from_nanos(299_999_997));
    let pace = Arc::new(Pace::default());
    let mut app = App::new();
    app.add_plugins(TestTimelinePlugins { tick_rate: rate });
    app.add_plugins(LocalPacePlugin {
        pace: Arc::clone(&pace),
        tick_rate: rate,
    });
    let bound = |app: &App| app.world().resource::<Time<Virtual>>().max_delta();
    // Each speed bounds the frame to 9 ticks of its own rate, and the way back to normal
    // gives the normal bound again, to the nanosecond, as no bound is scaled from the last.
    for speed in PaceSpeed::ALL {
        pace.set_speed(speed);
        app.update();
        assert_eq!(bound(&app), frame_most(speed.rate(rate)), "{speed:?}");
        pace.set_speed(PaceSpeed::Normal);
        app.update();
        assert_eq!(bound(&app), Duration::from_nanos(299_999_997), "{speed:?}");
    }
    // A server that sustains 100 Hz caps the fastest speed's 480 Hz, and leaves the normal
    // speed's 30 Hz: the clock follows the pace's rate, not its speed.
    let timeline = |app: &App| app.world().resource::<TimelineRate>().0;
    pace.set_speed(PaceSpeed::Fastest);
    pace.sustain(NonZeroU32::new(100).unwrap());
    app.update();
    let sustained = TickRate::hertz(NonZeroU32::new(100).unwrap());
    assert_eq!(
        (timeline(&app), bound(&app)),
        (sustained, frame_most(sustained))
    );
    pace.sustain(NonZeroU32::new(50).unwrap());
    app.update();
    assert_eq!(
        timeline(&app),
        TickRate::hertz(NonZeroU32::new(50).unwrap())
    );
    pace.set_speed(PaceSpeed::Normal);
    app.update();
    assert_eq!(
        (timeline(&app), bound(&app)),
        (rate, Duration::from_nanos(299_999_997))
    );
}
