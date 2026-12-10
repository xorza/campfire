use bevy_app::{App, Plugin};
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::prelude::*;
use bevy_replicon::client::confirm_history::ConfirmHistory;
use bevy_replicon::prelude::Signature;

use crate::pre_spawned::PreSpawned;

/// Matches an entity a client pre-spawned to the one its server replicates, by the hash of a
/// `PreSpawned` on each, which gives each side's entity its Replicon signature
/// (11-net-stack/replication.md, An unmatched pre-spawn expires when the server's applied state
/// reaches its tick). A client lists its own besides, by its `PreSpawnedReceiverPlugin`.
#[derive(Debug, Default)]
pub(crate) struct PreSpawnedPlugin;

impl Plugin for PreSpawnedPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(Self::sign);
    }
}

impl PreSpawnedPlugin {
    /// Gives a new pre-spawn the Replicon signature of its hash, so the entity one side
    /// replicates matches the one the other made. One that came replicated, with its
    /// `ConfirmHistory`, is matched already.
    fn sign(
        trigger: On<'_, '_, Add<PreSpawned>>,
        candidates: Query<'_, '_, &PreSpawned, (Without<ConfirmHistory>, Allow<Disabled>)>,
        mut commands: Commands<'_, '_>,
    ) {
        let entity = trigger.entity;
        let Ok(pre_spawn) = candidates.get(entity) else {
            return;
        };
        // The hash can be `None` when `PreSpawned` is inserted, and its hook computes it then.
        let hash = pre_spawn
            .hash()
            .expect("pre-spawn hash should have been calculated by a hook");
        let mut signature = Signature::from_hash(hash);
        if let Some(link) = pre_spawn.link {
            signature = signature.for_client(link);
        }
        commands.entity(entity).insert(signature);
    }
}
