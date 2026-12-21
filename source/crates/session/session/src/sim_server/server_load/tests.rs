use bevy_app::{App, First, Last};
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use campfire_host::SharedPace;
use campfire_math::TickRate;
use campfire_net_messages::MessagePlugin;
use campfire_net_timeline::{ClockPlugin, ClockSource};
use campfire_net_transport::TransportPlugin;

use super::*;
use crate::local_pace::PaceSystems;
use crate::net_protocol::NetProtocolPlugin;
use crate::sim_server::server_pace::ServerPacePlugin;

/// 25 ticks that took 250 ms of work, 10 ms each, are 100 Hz at a full load and 75 Hz at
/// three quarters, given at the window's end, 500 ms of real time, and not before. The next
/// window's 80 Hz is within an eighth of 75, 65.6 to 84.4, so the rate stands, and 90 Hz
/// moves it; a window that ran no tick, a paused match's, moves nothing; and a tick of 2 s
/// is 1 Hz at the least.
#[test]
fn a_window_gives_the_rate_its_work_sustains_once_it_moved_past_an_eighth() {
    let ms = Duration::from_millis;
    let hz = |hz| NonZeroU32::new(hz).unwrap();
    let mut window = LoadWindow::default();
    assert_eq!(window.take(ms(250), ms(125), 12), None);
    assert_eq!(window.take(ms(250), ms(125), 13), Some(hz(75)));
    // 32 ticks in 300 ms: 32 · 3 / (4 · 0.3) = 80 Hz.
    assert_eq!(window.take(ms(500), ms(300), 32), None);
    // 36 ticks in 300 ms: 90 Hz.
    assert_eq!(window.take(ms(500), ms(300), 36), Some(hz(90)));
    assert_eq!(window.take(ms(500), ms(0), 0), None);
    assert_eq!(window.take(ms(2_000), ms(2_000), 1), Some(hz(1)));
    // 65 Hz past 75 Hz's band below: 26 ticks in 300 ms.
    let mut window = LoadWindow::default();
    window.take(ms(500), ms(250), 25);
    assert_eq!(window.take(ms(500), ms(300), 26), Some(hz(65)));
}

/// A frame joins the window by the OS's clock alone: a driven run's frames, 300 ms each, join
/// none, so its rate is its pace's alone, whatever its machine's work; an OS clock's frames join
/// from the second, the first starting before the clock's first update, so the window holds the
/// real time since that update, its whole elapsed time, the first frame's delta being zero.
#[test]
fn a_frame_joins_the_window_by_the_os_clock_alone() {
    let app = |source, strategy| {
        let mut app = App::new();
        app.insert_resource(Clock::new(source));
        app.add_plugins((TimePlugin, ClockPlugin, TransportPlugin, MessagePlugin));
        NetProtocolPlugin::register_messages(&mut app);
        app.insert_resource(strategy);
        app.insert_resource(SharedPace::default());
        app.add_plugins(ServerPacePlugin {
            tick_rate: TickRate::hertz(NonZeroU32::new(30).unwrap()),
        });
        app.init_resource::<ServerLoad>();
        app.add_systems(First, ServerLoad::start.before(PaceSystems));
        app.add_systems(Last, ServerLoad::end);
        for _ in 0..3 {
            app.update();
        }
        app
    };
    let window = |app: &App| app.world().resource::<ServerLoad>().window.real;
    let elapsed = |app: &App| app.world().resource::<Time<Real>>().elapsed();
    let driven = app(
        ClockSource::Auto,
        TimeUpdateStrategy::ManualDuration(Duration::from_millis(300)),
    );
    assert_eq!(elapsed(&driven), Duration::from_millis(600));
    assert_eq!(window(&driven), Duration::ZERO);
    let os = app(ClockSource::Os, TimeUpdateStrategy::Automatic);
    assert_eq!(window(&os), elapsed(&os));
    assert!(!elapsed(&os).is_zero());
}
