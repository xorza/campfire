use bevy_app::{App, Plugin, PostUpdate, PreUpdate};
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_ecs::schedule::common_conditions::not;
use bevy_time::common_conditions::paused;
use campfire_net_timeline::TimelineSystems;
use campfire_net_transport::TransportSystems;

use crate::sync_systems::SyncSystems;

#[derive(Debug)]
pub(crate) struct TimelineSyncPlugin;

impl Plugin for TimelineSyncPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(PostUpdate, SyncSystems::Sync.run_if(not(paused)));
        // A packet's sample measures against the timeline at its receipt, so it advances first.
        app.configure_sets(
            PreUpdate,
            TimelineSystems::Advance.before(TransportSystems::Receive),
        );
    }
}
