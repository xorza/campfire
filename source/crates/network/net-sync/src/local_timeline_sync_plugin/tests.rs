use core::num::NonZeroU32;
use core::time::Duration;

use campfire_math::TickRate;
use campfire_net_connection::RemoteId;
use campfire_net_core::{NetTick, PeerId, TickInstant};

use super::*;
use crate::link_estimate::LinkEstimate;
use crate::timeline_sync_plugin::TimelineSyncPlugin;

const RATE: TickRate = TickRate::hertz(NonZeroU32::new(100).unwrap());

/// Localhost: zero RTT, zero jitter.
const LOCALHOST: LinkEstimate = LinkEstimate::new(Duration::ZERO, Duration::ZERO);

fn tick(tick: u32) -> TickInstant {
    TickInstant::from(NetTick::new(tick))
}

/// A client's app with the local timeline's sync, whose one link to its server holds a latency
/// estimate of [`LOCALHOST`], the default heartbeat, and no packet yet.
struct SyncApp {
    app: App,
    link: Entity,
}

impl SyncApp {
    fn new() -> Self {
        let mut app = App::new();
        app.insert_resource(TimelineRate(RATE));
        app.insert_resource(Time::<Fixed>::from_duration(RATE.period()));
        app.init_resource::<Time<Virtual>>();
        app.init_resource::<LocalTimeline>();
        app.init_resource::<NetworkingState>();
        app.add_plugins((TimelineSyncPlugin, LocalTimelineSyncPlugin));
        let estimator = LinkEstimator::sampled(Duration::ZERO);
        assert_eq!(estimator.estimate(), Some(LOCALHOST));
        let link = app
            .world_mut()
            .spawn((
                Client,
                RemoteId(PeerId::Server),
                Connected,
                RemoteTimeline::default(),
                estimator,
                Transport::default(),
            ))
            .id();
        app.world_mut().resource_mut::<NetworkingState>().topology = NetworkTopology::Client(link);
        Self { app, link }
    }

    /// Runs a frame in which a packet of the server's instant `remote` arrived, or one in which
    /// none did while the estimate stood at `remote`.
    fn frame(&mut self, remote: u32, packet: Packet) {
        let timeline = match packet {
            Packet::None => RemoteTimeline::at(tick(remote)),
            Packet::Arrived => RemoteTimeline::with_packet_at(tick(remote)),
        };
        self.app.world_mut().entity_mut(self.link).insert(timeline);
        self.app.update();
    }

    fn local_tick(&self) -> u32 {
        self.app.world().resource::<LocalTimeline>().tick().get()
    }

    fn sync(&self) -> &LocalTimelineSync {
        self.app.world().resource::<LocalTimelineSync>()
    }

    fn set_hold(&mut self, hold: TimelineHold) {
        *self.app.world_mut().resource_mut::<TimelineHold>() = hold;
    }

    fn virtual_time(&mut self) -> Mut<'_, Time<Virtual>> {
        self.app.world_mut().resource_mut::<Time<Virtual>>()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Packet {
    Arrived,
    None,
}

/// On localhost the objective is the server's present and 2 ticks: the first packet's frame
/// shifts the local timeline from 0 to 102. A frame with no packet takes no sample, however far
/// the estimate stands, and the next packet's does: 202 is 100 past the timeline, past the
/// largest error, so it steps there.
#[test]
fn a_frame_with_a_packet_takes_a_sample_and_one_without_takes_none() {
    let mut client = SyncApp::new();
    client.frame(100, Packet::None);
    assert!(!client.sync().is_synced());
    assert_eq!(client.local_tick(), 0);

    client.frame(100, Packet::Arrived);
    assert!(client.sync().is_synced());
    assert_eq!(client.local_tick(), 102);

    client.frame(200, Packet::None);
    assert_eq!(client.local_tick(), 102);
    client.frame(200, Packet::Arrived);
    assert_eq!(client.local_tick(), 202);
}

/// A paused virtual time takes no sample, a first one neither, and the frame after the pause
/// takes it. A change of the topology starts the sync again, at the first frame that runs: the
/// timeline waits for a packet, and steps to its objective whatever its error, here a tick
/// inside the band.
#[test]
fn a_paused_clock_takes_no_sample_and_a_change_of_topology_starts_the_sync_again() {
    let mut client = SyncApp::new();
    client.virtual_time().pause();
    client.frame(100, Packet::Arrived);
    assert!(!client.sync().is_synced());
    assert_eq!(client.local_tick(), 0);

    client.virtual_time().unpause();
    client.frame(100, Packet::Arrived);
    assert_eq!(client.local_tick(), 102);

    // A tick ahead of the objective is in the band: no step, and no speed but 1.
    client.frame(99, Packet::Arrived);
    assert_eq!(client.local_tick(), 102);
    assert_eq!(client.sync().relative_speed(), 1.0);

    let link = client.link;
    client.virtual_time().pause();
    client
        .app
        .world_mut()
        .resource_mut::<NetworkingState>()
        .topology = NetworkTopology::Client(link);
    client.frame(99, Packet::Arrived);
    assert!(client.sync().is_synced());
    client.virtual_time().unpause();
    client.frame(99, Packet::None);
    assert!(!client.sync().is_synced());
    assert_eq!(client.local_tick(), 102);
    client.frame(99, Packet::Arrived);
    assert!(client.sync().is_synced());
    assert_eq!(client.local_tick(), 101);
}

/// The sync alone writes the virtual time's speed: 1 while the client is not synced, whatever
/// the application wrote, and the controller's once it is. Two ticks ahead of its objective for
/// 3 samples, the timeline slows to 1 / (1 + 0.05 × 2 × 2 / 10) = 1 / 1.02, and an app that is no
/// client runs at 1 again.
#[test]
fn the_sync_alone_sets_the_virtual_time_s_speed() {
    let mut client = SyncApp::new();
    client.virtual_time().set_relative_speed(0.5);
    client.frame(100, Packet::None);
    assert_eq!(client.virtual_time().relative_speed(), 1.0);

    client.frame(100, Packet::Arrived);
    assert_eq!(client.local_tick(), 102);
    for _ in 0..2 {
        client.frame(98, Packet::Arrived);
        assert_eq!(client.virtual_time().relative_speed(), 1.0);
    }
    client.frame(98, Packet::Arrived);
    assert_eq!(client.local_tick(), 102);
    assert_eq!(client.virtual_time().relative_speed(), 1.0 / 1.02);
    // Held by prediction, the timeline stands, and runs at the controller's speed once let go.
    for (hold, speed) in [(TimelineHold::Held, 0.0), (TimelineHold::Runs, 1.0 / 1.02)] {
        client.set_hold(hold);
        client.frame(98, Packet::None);
        assert_eq!(client.virtual_time().relative_speed(), speed, "{hold:?}");
    }

    client
        .app
        .world_mut()
        .resource_mut::<NetworkingState>()
        .topology = NetworkTopology::Undefined;
    client.frame(98, Packet::Arrived);
    assert_eq!(client.virtual_time().relative_speed(), 1.0);
}

/// A link that connects or disconnects starts the sync again, and lets a hold go.
#[test]
fn a_connection_and_a_disconnection_start_the_sync_again() {
    let mut client = SyncApp::new();
    client.frame(100, Packet::Arrived);
    assert!(client.sync().is_synced());
    client.set_hold(TimelineHold::Held);
    let link = client.link;
    client
        .app
        .world_mut()
        .entity_mut(link)
        .insert(Disconnected::default());
    assert!(!client.sync().is_synced());
    assert_eq!(
        *client.app.world().resource::<TimelineHold>(),
        TimelineHold::Runs
    );

    client.app.world_mut().entity_mut(link).insert(Connected);
    client.frame(100, Packet::Arrived);
    assert!(client.sync().is_synced());
    client.set_hold(TimelineHold::Held);
    client
        .app
        .world_mut()
        .entity_mut(link)
        .remove::<Connected>()
        .insert(Connected);
    assert!(!client.sync().is_synced());
    assert_eq!(
        *client.app.world().resource::<TimelineHold>(),
        TimelineHold::Runs
    );
}
