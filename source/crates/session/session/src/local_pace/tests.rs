use std::num::NonZeroU32;

use campfire_net_timeline::internals::TestTimelinePlugins;

use super::*;

#[test]
fn a_frames_bound_is_nine_ticks_of_its_rate_and_the_pause_stands_the_clock() {
    // At 30 ticks a second a tick is 33,333,333 ns, and a frame's 9 are 299,999,997 ns.
    let rate = TickRate::hertz(NonZeroU32::new(30).unwrap());
    assert_eq!(frame_most(rate), Duration::from_nanos(299_999_997));
    let pace = SharedPace::default();
    let mut app = App::new();
    app.add_plugins(TestTimelinePlugins { tick_rate: rate });
    app.insert_resource(pace.clone());
    app.add_plugins(LocalPacePlugin);
    let pace = pace.0;
    let paused = |app: &App| app.world().resource::<Time<Virtual>>().is_paused();
    app.update();
    assert!(!paused(&app));
    pace.set_paused(true);
    app.update();
    assert!(paused(&app));
    pace.set_paused(false);
    app.update();
    assert!(!paused(&app));
}
