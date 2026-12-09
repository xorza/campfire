use bevy_app::{App, Plugin, PostUpdate, PreUpdate};
use bevy_ecs::prelude::*;
use bevy_time::{Time, Virtual};
use campfire_net_connection::Client;
use campfire_net_connection::Connected;
use campfire_net_connection::Disconnected;
use campfire_net_connection::NetworkTopology;
use campfire_net_connection::NetworkingState;
use campfire_net_core::TickSpan;
use campfire_net_messages::RemoteEvent;
use campfire_net_replication::SenderHello;
use campfire_net_sync::LinkEstimator;
use campfire_net_sync::RemoteTimeline;
use campfire_net_sync::SyncSystems;
use campfire_net_timeline::Clock;
use campfire_net_timeline::TimelineRate;
use campfire_net_timeline::TimelineSystems;
use tracing::{debug, trace};

use crate::interpolation_setup::InterpolationSetup;
use crate::interpolation_timeline::InterpolationTimeline;

#[derive(Debug)]
pub(crate) struct InterpolationTimelinePlugin;

impl InterpolationTimelinePlugin {
    /// A client's link that connects or disconnects starts the timeline again.
    fn handle_connect(
        trigger: On<'_, '_, Add<Connected>>,
        clients: Query<'_, '_, (), With<Client>>,
        mut timeline: ResMut<'_, InterpolationTimeline>,
    ) {
        if clients.contains(trigger.entity) {
            timeline.reset_link();
        }
    }

    fn handle_disconnect(
        trigger: On<'_, '_, Add<Disconnected>>,
        clients: Query<'_, '_, (), With<Client>>,
        mut timeline: ResMut<'_, InterpolationTimeline>,
    ) {
        if clients.contains(trigger.entity) {
            timeline.reset_link();
        }
    }

    /// Keeps the replication interval the client's one replication source advertises, which a
    /// sender that replicates each frame gives as zero.
    fn receive_sender_hello(
        trigger: On<'_, '_, RemoteEvent<SenderHello>>,
        tick_rate: Res<'_, TimelineRate>,
        networking: Res<'_, NetworkingState>,
        mut timeline: ResMut<'_, InterpolationTimeline>,
    ) {
        if !networking.peer_map.contains_key(&trigger.from) {
            return;
        }
        let interval = trigger.event.send_interval.to_duration(tick_rate.0);
        debug!("Updating remote send interval to {:?}", interval);
        timeline.set_remote_send_interval(interval);
    }

    /// Takes the frame's sample of a client's timeline against its server's, on a frame that
    /// brought a packet, once the server's hello gave its send interval. The set runs it only
    /// while the virtual time runs, as the timeline's advance does ([`SyncSystems::Sync`]).
    fn sync_timeline(
        tick_rate: Res<'_, TimelineRate>,
        networking: Res<'_, NetworkingState>,
        setup: Res<'_, InterpolationSetup>,
        mut timeline: ResMut<'_, InterpolationTimeline>,
        remotes: Query<'_, '_, (&RemoteTimeline, &LinkEstimator), (With<Client>, With<Connected>)>,
    ) {
        // A change of the links resets the controller without rewinding the presentation cursor:
        // the sample below can snap it to a new objective at once.
        let NetworkTopology::Client(client) = &networking.topology else {
            timeline.reset();
            return;
        };
        if networking.is_changed() {
            timeline.reset();
        }
        let Ok((remote, estimator)) = remotes.get(*client) else {
            return;
        };
        if !remote.has_received_packet() {
            return;
        }
        let (Some(link), Some(send_interval)) =
            (estimator.estimate(), timeline.remote_send_interval())
        else {
            return;
        };
        let rate = tick_rate.0;
        let objective =
            remote.newest_data(link, rate) - setup.lag(send_interval, link.jitter(), rate);
        let before = timeline.now();
        timeline.sync(setup.sync(), objective);
        trace!(
            target: "campfire_net_debug::sync",
            kind = "interpolation_sync",
            source = ?client,
            ?before,
            after = ?timeline.now(),
            ?objective,
            relative_speed = timeline.relative_speed(),
            "synchronized the application-global presentation timeline"
        );
    }

    /// Advances the timeline in `PreUpdate` by the frame's time on the app's clock at the
    /// timeline's own speed, clamped and paused as [`Time<Virtual>`] is, but not at its speed,
    /// which the local timeline's synchronization sets; real time passes during a rollback too
    /// (11-net-stack/time.md, One clock per app, owned by the stack).
    pub(crate) fn advance_timeline(
        clock: Res<'_, Clock>,
        virtual_time: Res<'_, Time<Virtual>>,
        tick_rate: Res<'_, TimelineRate>,
        mut timeline: ResMut<'_, InterpolationTimeline>,
    ) {
        if virtual_time.is_paused() {
            return;
        }
        let delta = clock
            .delta()
            .min(virtual_time.max_delta())
            .mul_f64(f64::from(timeline.relative_speed()));
        trace!("Interpolation timeline advance by {delta:?}");
        timeline.advance(TickSpan::from_duration(delta, tick_rate.0));
    }
}

impl Plugin for InterpolationTimelinePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InterpolationTimeline>();
        app.init_resource::<InterpolationSetup>();
        app.add_observer(Self::handle_connect);
        app.add_observer(Self::handle_disconnect);
        app.add_systems(PostUpdate, Self::sync_timeline.in_set(SyncSystems::Sync));
        app.add_systems(
            PreUpdate,
            Self::advance_timeline.in_set(TimelineSystems::Advance),
        );
        app.add_observer(Self::receive_sender_hello);
    }
}

#[cfg(test)]
mod tests;
