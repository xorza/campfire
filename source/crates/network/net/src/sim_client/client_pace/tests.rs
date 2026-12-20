use std::num::NonZeroU32;
use std::time::Duration;

use bevy_app::{App, Update};
use bevy_time::{Time, Virtual};
use campfire_log::internals::LogCheck;
use campfire_math::TickRate;
use campfire_net_link::Link;
use campfire_net_messages::MessagePlugin;
use campfire_net_timeline::TimelineRate;
use campfire_net_timeline::internals::TestTimelinePlugins;
use campfire_net_transport::TransportPlugin;

use super::*;
use crate::local_pace::frame_most;
use crate::net_protocol::{MatchChannel, NetProtocolPlugin};

#[test]
fn a_client_runs_at_the_last_rate_its_server_told_and_refuses_one_past_the_fastest() {
    // A 30 Hz session, whose fastest speed is 480 Hz.
    let check = LogCheck::start();
    let hz = |hz| TickRate::hertz(NonZeroU32::new(hz).unwrap());
    let mut app = App::new();
    app.add_plugins((TransportPlugin, MessagePlugin));
    app.add_plugins(TestTimelinePlugins { tick_rate: hz(30) });
    NetProtocolPlugin::register_messages(&mut app);
    app.insert_resource(MatchRate::new(NonZeroU32::new(30).unwrap()));
    app.add_systems(Update, ClientPace::follow);
    let client = app.world_mut().spawn((Client, Link::default())).id();
    let tell = |app: &mut App, rates: &[TickRate]| {
        let mut client = app.world_mut().entity_mut(client);
        let mut receiver = client.get_mut::<MessageReceiver<ServerRate>>().unwrap();
        for &rate in rates {
            receiver.bridge_push::<MatchChannel>(ServerRate::of(rate));
        }
        app.update();
    };
    let clock = |app: &App| {
        let virtual_time = app.world().resource::<Time<Virtual>>();
        (
            app.world().resource::<TimelineRate>().0,
            virtual_time.max_delta(),
        )
    };
    // Of two rates in one frame, the last holds, with its frame's bound; a frame told none keeps
    // it.
    tell(&mut app, &[hz(60), hz(23)]);
    assert_eq!(clock(&app), (hz(23), frame_most(hz(23))));
    tell(&mut app, &[]);
    assert_eq!(clock(&app).0, hz(23));
    // The fastest speed's 480 Hz holds; 481 Hz is past it, refused, and the rate stands.
    tell(&mut app, &[hz(480)]);
    assert_eq!(clock(&app).0, hz(480));
    tell(&mut app, &[hz(481)]);
    assert_eq!(clock(&app), (hz(480), Duration::from_nanos(2_083_333 * 9)));
    assert_eq!(
        check.take::<ServerRateRefused>(),
        [ServerRateRefused {
            ticks: NonZeroU32::new(481).unwrap(),
            seconds: NonZeroU32::MIN,
        }]
    );
}
