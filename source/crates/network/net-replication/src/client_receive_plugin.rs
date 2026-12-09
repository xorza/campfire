use bevy_app::prelude::PreUpdate;
use bevy_app::prelude::{App, Plugin};
use bevy_ecs::prelude::{IntoScheduleConfigs, resource_exists};
use bevy_replicon::client::ClientSystems;
use bevy_replicon::shared::replication::registry::ReplicationRegistry;
use bevy_replicon::shared::server_entity_map::ServerEntityMap;

use crate::despawn;
use crate::interpolated_despawn::InterpolatedDespawn;
use crate::remote_parent::RemoteParent;

/// What a client does with the replication it receives, past Replicon's own apply: a despawn
/// waits for the interpolation where its entity is interpolated, and a child whose parent came
/// after it is attached.
#[derive(Debug)]
pub(crate) struct ClientReceivePlugin;

impl Plugin for ClientReceivePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InterpolatedDespawn>();
        app.init_resource::<ReplicationRegistry>();
        app.world_mut()
            .resource_mut::<ReplicationRegistry>()
            .despawn = despawn::receive;
        app.add_systems(
            PreUpdate,
            RemoteParent::attach
                .after(ClientSystems::Receive)
                .run_if(resource_exists::<ServerEntityMap>),
        );
    }
}
