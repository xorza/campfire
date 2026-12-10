use core::num::NonZeroU32;
use core::time::Duration;

use campfire_math::{Num, TickRate};
use campfire_net_connection::RemoteId;
use campfire_net_core::{Instant, NetTick, PeerId, PositiveTickSpan, TickInstant};
use campfire_net_sync::{LinkEstimate, SyncMargins, SyncPlugins, SyncSetup};

use super::*;

const RATE: TickRate = TickRate::hertz(NonZeroU32::new(100).unwrap());

fn tick(tick: u32) -> TickInstant {
    TickInstant::from(NetTick::new(tick))
}

fn instant(text: &str) -> TickInstant {
    TickInstant::try_from(text.parse::<Num>().unwrap()).unwrap()
}

/// A client's app with the interpolation timeline, whose one link to its server took its
/// handshake's RTT samples and no packet yet. Its clock stands, so only a sync moves the
/// timeline.
struct InterpolationApp {
    app: App,
    link: Entity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Packet {
    Arrived,
    None,
}

impl InterpolationApp {
    fn new(rtt: Duration) -> Self {
        let mut app = App::new();
        app.insert_resource(TimelineRate(RATE));
        app.insert_resource(Clock::frame_at(Instant::ZERO, Duration::ZERO));
        app.init_resource::<Time<Virtual>>();
        app.init_resource::<NetworkingState>();
        app.add_plugins(SyncPlugins);
        app.add_plugins(InterpolationTimelinePlugin);
        let link = app
            .world_mut()
            .spawn((
                Client,
                RemoteId(PeerId::Server),
                Connected,
                RemoteTimeline::default(),
                LinkEstimator::sampled(rtt),
            ))
            .id();
        app.world_mut().resource_mut::<NetworkingState>().topology = NetworkTopology::Client(link);
        Self { app, link }
    }

    fn link_estimate(&self) -> LinkEstimate {
        self.app
            .world()
            .get::<LinkEstimator>(self.link)
            .unwrap()
            .estimate()
            .unwrap()
    }

    /// The server's hello, with the interval it replicates at.
    fn hello(&mut self, send_interval_ticks: u32) {
        let link = self.link;
        self.app.world_mut().trigger(RemoteEvent {
            event: SenderHello {
                send_interval: PositiveTickSpan::from_ticks(send_interval_ticks),
                link,
            },
            from: PeerId::Server,
            link,
        });
    }

    /// Runs a frame in which the estimate of the server's present is `present`, and in which a
    /// packet arrived or none did.
    fn frame(&mut self, present: u32, packet: Packet) {
        let remote = match packet {
            Packet::None => RemoteTimeline::at(tick(present)),
            Packet::Arrived => RemoteTimeline::with_packet_at(tick(present)),
        };
        self.app.world_mut().entity_mut(self.link).insert(remote);
        self.app.update();
    }

    fn timeline(&mut self) -> Mut<'_, InterpolationTimeline> {
        self.app.world_mut().resource_mut::<InterpolationTimeline>()
    }
}

/// The timeline has no objective before the server's hello: a packet's frame takes no sample.
/// A hello of a zero interval, as a server that replicates each frame sends, counts as a tick:
/// from a present of 100 on localhost the lag is 2 × 1 tick and the tail of 1, so the first
/// sample moves the timeline to 97. A frame with no packet takes none.
#[test]
fn the_timeline_waits_for_the_hello_and_takes_a_zero_interval_as_a_tick() {
    let mut client = InterpolationApp::new(Duration::ZERO);
    client.frame(100, Packet::Arrived);
    assert!(!client.timeline().is_synced());
    assert_eq!(client.timeline().now(), TickInstant::ZERO);

    client.hello(0);
    assert_eq!(
        client.timeline().remote_send_interval(),
        Some(Duration::ZERO)
    );
    client.frame(100, Packet::None);
    assert!(!client.timeline().is_synced());
    client.frame(100, Packet::Arrived);
    assert!(client.timeline().is_synced());
    assert_eq!(client.timeline().now(), tick(97));

    // Past the largest error, a frame with no packet leaves the timeline, and a packet's moves
    // it: 200 - 3.
    client.frame(200, Packet::None);
    assert_eq!(client.timeline().now(), tick(97));
    client.frame(200, Packet::Arrived);
    assert_eq!(client.timeline().now(), tick(197));
}

/// The objective counts the link: with a hello of 4 ticks over a link of 20 ms, the newest state
/// is 1 tick behind a present of 100, and the lag is 2 × 4 ticks, the tail of 1, and 4 jitters,
/// each 20 ms × 25/144 = 3.472222 ms, so 13.888888 ms: 99 - 9 - 1.3888888. A hello from a peer
/// the app has no link to changes nothing.
#[test]
fn the_objective_trails_the_newest_state_by_the_link_s_lag() {
    let mut client = InterpolationApp::new(Duration::from_millis(20));
    assert_eq!(
        client.link_estimate(),
        LinkEstimate::new(Duration::from_millis(20), Duration::from_nanos(3_472_222))
    );
    let link = client.link;
    client.app.world_mut().trigger(RemoteEvent {
        event: SenderHello {
            send_interval: PositiveTickSpan::from_ticks(9),
            link,
        },
        from: PeerId::Entity(7),
        link,
    });
    assert_eq!(client.timeline().remote_send_interval(), None);

    client.hello(4);
    assert_eq!(
        client.timeline().remote_send_interval(),
        Some(Duration::from_millis(40))
    );
    client.frame(100, Packet::Arrived);
    assert_eq!(
        client.timeline().now(),
        tick(90) - TickSpan::from_duration(Duration::from_nanos(13_888_888), RATE)
    );
}

/// A paused virtual time takes no sample, as the timeline stands, and the frame after the pause
/// takes it; a sample then slews an error that repeats and steps one past the largest. With a
/// speed change at the first error and a factor of 2, 2.5 ticks ahead of 97 runs at
/// 1 / (1 + 1 × 2 × 2.5 / 10) = 1 / 1.5 and leaves the cursor, and 10.5 ticks ahead moves it
/// back. An app that is no client is not synced.
#[test]
fn the_timeline_takes_no_sample_while_paused_then_slews_and_steps() {
    let mut client = InterpolationApp::new(Duration::ZERO);
    client.app.insert_resource(InterpolationSetup::new(
        Duration::from_millis(5),
        2.0,
        SyncSetup::new(SyncMargins::default(), 1, 2.0),
    ));
    client.hello(0);
    client
        .app
        .world_mut()
        .resource_mut::<Time<Virtual>>()
        .pause();
    client.frame(100, Packet::Arrived);
    assert!(!client.timeline().is_synced());
    assert_eq!(client.timeline().now(), TickInstant::ZERO);

    client
        .app
        .world_mut()
        .resource_mut::<Time<Virtual>>()
        .unpause();
    client.frame(100, Packet::Arrived);
    assert_eq!(client.timeline().now(), tick(97));
    assert_eq!(client.timeline().relative_speed(), 1.0);

    client.timeline().set_now(instant("99.5"));
    client.frame(100, Packet::Arrived);
    assert_eq!(client.timeline().now(), instant("99.5"));
    assert_eq!(client.timeline().relative_speed(), 1.0 / 1.5);

    client.timeline().set_now(instant("107.5"));
    client.frame(100, Packet::Arrived);
    assert_eq!(client.timeline().now(), tick(97));
    assert_eq!(client.timeline().relative_speed(), 1.0);

    // A change of the links makes the next sample a first one: a tick ahead, in the band, steps.
    client.timeline().set_now(tick(98));
    client.frame(100, Packet::Arrived);
    assert_eq!(client.timeline().now(), tick(98));
    let link = client.link;
    client
        .app
        .world_mut()
        .resource_mut::<NetworkingState>()
        .topology = NetworkTopology::Client(link);
    client.frame(100, Packet::Arrived);
    assert_eq!(client.timeline().now(), tick(97));

    client
        .app
        .world_mut()
        .resource_mut::<NetworkingState>()
        .topology = NetworkTopology::Undefined;
    client.frame(100, Packet::Arrived);
    assert!(!client.timeline().is_synced());
    assert_eq!(client.timeline().now(), tick(97));
}

/// A link that connects or disconnects starts the timeline again, its cursor and its send
/// interval too.
#[test]
fn a_connection_and_a_disconnection_start_the_timeline_again() {
    let mut client = InterpolationApp::new(Duration::ZERO);
    let link = client.link;
    for reconnect in [false, true] {
        client.hello(4);
        client.frame(100, Packet::Arrived);
        assert_eq!(client.timeline().now(), tick(91));
        let mut entity = client.app.world_mut().entity_mut(link);
        if reconnect {
            entity.remove::<Connected>().insert(Connected);
        } else {
            entity.insert(Disconnected::default()).insert(Connected);
        }
        assert!(!client.timeline().is_synced());
        assert_eq!(client.timeline().now(), TickInstant::ZERO);
        assert_eq!(client.timeline().remote_send_interval(), None);
    }
}

/// The timeline advances by the frame's time on the app's clock at its own speed, clamped as the
/// virtual time is, and not at the virtual time's speed, which the local timeline's
/// synchronization sets; a paused virtual time holds it. At 64 Hz a tick is 15.625 ms.
#[test]
fn the_interpolation_timeline_advances_by_the_clamped_clock_time() {
    let period = Duration::from_micros(15_625);
    let rate = TickRate::try_from(64).unwrap();
    let advance = |virtual_speed: f32, paused: bool, delta: Duration| {
        let mut app = App::new();
        let mut virtual_time = Time::<Virtual>::default();
        virtual_time.set_relative_speed(virtual_speed);
        if paused {
            virtual_time.pause();
        }
        app.insert_resource(virtual_time);
        app.insert_resource(Clock::frame_at(Instant::ZERO, delta));
        app.insert_resource(TimelineRate(rate));
        app.add_systems(PreUpdate, InterpolationTimelinePlugin::advance_timeline);
        app.init_resource::<InterpolationTimeline>();
        app.update();
        app.world().resource::<InterpolationTimeline>().now()
    };

    // Two ticks of the clock's time, whatever the virtual speed.
    assert_eq!(advance(1.0, false, period * 2), tick(2));
    assert_eq!(advance(2.0, false, period * 2), tick(2));
    // 500 ms clamps to the virtual time's 250 ms: 250 / 15.625 = 16 ticks.
    assert_eq!(advance(1.0, false, Duration::from_millis(500)), tick(16));
    assert_eq!(advance(1.0, true, period * 2), tick(0));

    // At its own speed: 10 ticks behind its objective with a factor of 2, the timeline runs at
    // 1 + 1 × 2 × 10 / 10 = 3, so a tick of the clock's time is 3 ticks.
    let mut timeline = InterpolationTimeline::at(tick(90));
    let setup = SyncSetup::new(SyncMargins::default(), 1, 2.0);
    timeline.sync(&setup, tick(90));
    timeline.sync(&setup, tick(100));
    assert_eq!(timeline.relative_speed(), 3.0);
    let mut app = App::new();
    app.init_resource::<Time<Virtual>>();
    app.insert_resource(Clock::frame_at(Instant::ZERO, period));
    app.insert_resource(TimelineRate(rate));
    app.insert_resource(timeline);
    app.add_systems(PreUpdate, InterpolationTimelinePlugin::advance_timeline);
    app.update();
    assert_eq!(
        app.world().resource::<InterpolationTimeline>().now(),
        tick(93)
    );
}
