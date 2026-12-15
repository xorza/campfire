use bevy_app::{App, Last, Plugin, PostUpdate};
use bevy_ecs::prelude::*;
use bevy_time::{Fixed, Time, Virtual};
use campfire_net_connection::Client;
use campfire_net_connection::Connected;
use campfire_net_connection::Disconnected;
use campfire_net_connection::NetworkTopology;
use campfire_net_connection::NetworkingState;
use campfire_net_timeline::LocalTimeline;
use campfire_net_timeline::LocalTimelineShift;
use campfire_net_timeline::TimelineRate;
use campfire_net_transport::Transport;
use tracing::trace;

use crate::input_timeline_setup::InputTimelineSetup;
use crate::link_estimator::LinkEstimator;
use crate::link_timing::LinkTiming;
use crate::local_timeline_sync::LocalTimelineSync;
use crate::remote_timeline::RemoteTimeline;
use crate::sync_systems::SyncSystems;
use crate::timeline_hold::TimelineHold;
use crate::timeline_vitals::TimelineSample;

/// Synchronizes the application-global `LocalTimeline` without maintaining a shadow clock.
#[derive(Debug, Default)]
pub(crate) struct LocalTimelineSyncPlugin;

impl LocalTimelineSyncPlugin {
    /// A client's link that connects or disconnects starts the sync again: the timeline waits for
    /// its first sample of the new link, and runs, as no hold outlives its link.
    fn handle_connect(
        trigger: On<'_, '_, Add<Connected>>,
        clients: Query<'_, '_, (), With<Client>>,
        (mut sync, mut hold): (ResMut<'_, LocalTimelineSync>, ResMut<'_, TimelineHold>),
    ) {
        if clients.contains(trigger.entity) {
            sync.reset();
            hold.set_if_neq(TimelineHold::Runs);
        }
    }

    fn handle_disconnect(
        trigger: On<'_, '_, Add<Disconnected>>,
        clients: Query<'_, '_, (), With<Client>>,
        (mut sync, mut hold): (ResMut<'_, LocalTimelineSync>, ResMut<'_, TimelineHold>),
    ) {
        if clients.contains(trigger.entity) {
            sync.reset();
            hold.set_if_neq(TimelineHold::Runs);
        }
    }

    /// Paces `Time<Virtual>` by the controller's factor while a client is synchronized, or stands
    /// it while prediction holds the timeline, else by 1, as its one writer (11-net-stack/time.md,
    /// The sync alone writes the virtual time's speed).
    fn update_virtual_time(
        networking: Res<'_, NetworkingState>,
        local_timeline: Res<'_, LocalTimeline>,
        (sync, hold): (Res<'_, LocalTimelineSync>, Res<'_, TimelineHold>),
        mut virtual_time: ResMut<'_, Time<Virtual>>,
    ) {
        let factor = match (sync.is_synced() && networking.topology.is_client(), *hold) {
            (false, _) => 1.0,
            (true, TimelineHold::Runs) => sync.relative_speed(),
            (true, TimelineHold::Held) => 0.0,
        };
        virtual_time.set_relative_speed(factor);
        trace!(
            target: "campfire_net_debug::sync",
            kind = "relative_speed",
            timeline = "LocalTimeline",
            tick = local_timeline.tick().get(),
            relative_speed = factor,
            "local timeline synchronization speed applied to Virtual time"
        );
    }

    /// Takes the frame's sample of a client's local timeline against its server's, on a frame
    /// that brought a packet. The set runs it only while the virtual time runs
    /// ([`SyncSystems::Sync`]).
    #[expect(
        clippy::too_many_arguments,
        reason = "a Bevy system takes each resource it reads"
    )]
    fn sync_timelines(
        tick_rate: Res<'_, TimelineRate>,
        fixed_time: Res<'_, Time<Fixed>>,
        networking: Res<'_, NetworkingState>,
        setup: Res<'_, InputTimelineSetup>,
        local_timeline: Res<'_, LocalTimeline>,
        mut sync: ResMut<'_, LocalTimelineSync>,
        remotes: Query<
            '_,
            '_,
            (&RemoteTimeline, &LinkEstimator, &Transport),
            (With<Client>, With<Connected>),
        >,
        mut commands: Commands<'_, '_>,
    ) {
        if networking.is_changed() {
            sync.reset();
        }
        let NetworkTopology::Client(client) = &networking.topology else {
            return;
        };
        let Ok((remote, estimator, transport)) = remotes.get(*client) else {
            return;
        };
        if !remote.has_received_packet() {
            return;
        }
        let Some(link) = estimator.estimate() else {
            return;
        };
        let timing = LinkTiming {
            estimate: Some(link),
            heartbeat: transport.heartbeat(),
        };
        sync.set_link_input_delay(&setup, timing, tick_rate.0);
        let local_now = local_timeline.now(&fixed_time);
        let remote_estimate = remote.current_estimate();
        let objective = remote_estimate + sync.lead(&setup, link, tick_rate.0);
        let shift = sync.sync(&setup.sync, local_now, objective);
        let sample = TimelineSample {
            lead: local_now - remote_estimate,
            error: local_now - objective,
            correction: sync.correction(shift.is_some()),
        };
        sync.vitals.record(sample, tick_rate.0);
        trace!(
            target: "campfire_net_debug::sync",
            kind = "sync_sample",
            source = ?client,
            timeline = "LocalTimeline",
            local_tick = local_now.tick().get(),
            ?remote_estimate,
            ?objective,
            ?shift,
            relative_speed = sync.relative_speed(),
            ?link,
            "local timeline sync sampled"
        );
        if let Some(delta) = shift {
            commands.trigger(LocalTimelineShift { delta });
        }
    }

    /// Apply a whole-tick synchronization correction to the authoritative [`LocalTimeline`].
    ///
    /// Input, prediction, and pre-spawn observers receive the same event and shift their indexed
    /// histories consistently with the world clock.
    fn handle_local_timeline_shift(
        trigger: On<'_, '_, LocalTimelineShift>,
        mut local_timeline: ResMut<'_, LocalTimeline>,
    ) {
        local_timeline.shift(trigger.delta);
        trace!(
            target: "campfire_net_debug::sync",
            kind = "local_timeline_shift_apply",
            timeline = "LocalTimeline",
            tick_span = trigger.delta,
            local_tick = local_timeline.tick().get(),
            "applied LocalTimelineShift to LocalTimeline"
        );
    }
}

impl Plugin for LocalTimelineSyncPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LocalTimelineSync>();
        app.init_resource::<InputTimelineSetup>();
        app.init_resource::<TimelineHold>();

        app.add_observer(Self::handle_connect);
        app.add_observer(Self::handle_disconnect);
        app.add_observer(Self::handle_local_timeline_shift);
        app.add_systems(PostUpdate, Self::sync_timelines.in_set(SyncSystems::Sync));
        app.add_systems(Last, Self::update_virtual_time);
    }
}

#[cfg(test)]
mod tests;
