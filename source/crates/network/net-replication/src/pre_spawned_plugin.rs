use bevy_app::{App, Plugin, PostUpdate};
use bevy_ecs::prelude::*;
use bevy_ecs::world::DeferredWorld;
use bevy_replicon::client::confirm_history::ConfirmHistory;
use bevy_replicon::prelude::Signature;
use campfire_net_connection::Client;
use campfire_net_connection::Connected;
use campfire_net_timeline::LocalTimeline;

use crate::confirmed_tick_map::ConfirmedTickMap;
use crate::pre_spawned::PreSpawned;
use crate::pre_spawned_receiver::PreSpawnedReceiver;
use crate::pre_spawned_systems::PreSpawnedSystems;
use crate::replication_receiver::ReplicationReceiver;

/// Matches an entity a client pre-spawned to the one its server replicates, by the hash of a
/// `PreSpawned` on each (11-net-stack/replication.md, An unmatched pre-spawn expires when the
/// server's applied state reaches its tick).
#[derive(Debug, Default)]
pub(crate) struct PreSpawnedPlugin;

impl Plugin for PreSpawnedPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PreSpawnedReceiver>();
        app.configure_sets(PostUpdate, PreSpawnedSystems::CleanUp);
        app.add_observer(Self::register_pre_spawn);
        app.add_observer(Self::cleanup_matched_pre_spawn);
        app.add_observer(PreSpawnedReceiver::cleanup_removed_pre_spawn);
        app.add_observer(PreSpawnedReceiver::cleanup_despawned_pre_spawn);
    }
}

impl PreSpawnedPlugin {
    /// For all newly added pre-spawns, register receiver-side lifecycle state
    /// and insert a Replicon Signature so incoming replicated entities can be
    /// matched to the local entity.
    fn register_pre_spawn(
        trigger: On<'_, '_, Add<PreSpawned>>,
        timeline: Res<'_, LocalTimeline>,
        query: Query<
            '_,
            '_,
            &PreSpawned,
            // Do not treat a replicated PreSpawned component that already has a
            // ConfirmHistory as a new local matching candidate.
            Without<ConfirmHistory>,
        >,
        connected_receivers: Query<
            '_,
            '_,
            (),
            (With<Client>, With<Connected>, With<ReplicationReceiver>),
        >,
        mut receiver: ResMut<'_, PreSpawnedReceiver>,
        mut commands: Commands<'_, '_>,
    ) {
        let entity = trigger.entity;
        let Ok(pre_spawn) = query.get(entity) else {
            return;
        };
        // the hash can be None when PreSpawned is inserted, but the component
        // hook will calculate it, so it can't be None here.
        let hash = pre_spawn
            .hash()
            .expect("pre-spawn hash should have been calculated by a hook");

        // Only receiver-side pre-spawns need expiry and rollback bookkeeping. PreSpawnedPlugin
        // also runs in authoritative server worlds, which keep their entities.
        if !connected_receivers.is_empty() {
            let tick = timeline.simulated_tick();
            assert!(
                tick.is_some(),
                "a receiver pre-spawns {entity:?} outside FixedMain, where no tick is simulated: \
                 a rollback despawns it, and its replay makes it again only in FixedMain"
            );
            // Two candidates of one hash are a caller's logic error: Replicon keeps the first and
            // the other never matches.
            debug_assert!(
                receiver.unmatched.iter().all(|&(_, other)| {
                    query.get(other).ok().and_then(PreSpawned::hash) != Some(hash)
                }),
                "{entity:?} pre-spawns the hash {hash:#018x}, which an unmatched pre-spawn holds \
                 already: give each pre-spawn its own hash"
            );
            receiver.register_unmatched_entity(tick.unwrap(), entity);
        }

        let mut signature = Signature::from_hash(hash);
        if let Some(link) = pre_spawn.link {
            signature = signature.for_client(link);
        }
        commands.entity(entity).insert(signature);
    }

    /// Despawns the receiver's pre-spawned entities that the server state applied here reaches
    /// unmatched. Replicon applies a mutate message only once its update tick is applied, and it
    /// sends one each send, so the latest completed confirmed tick means that each entity the
    /// server spawned through its tick is here.
    pub(crate) fn expire_unmatched_pre_spawns(
        confirmed_ticks: Res<'_, ConfirmedTickMap>,
        mut receiver: ResMut<'_, PreSpawnedReceiver>,
        mut commands: Commands<'_, '_>,
    ) {
        if let Some(confirmed) = confirmed_ticks.last_confirmed_tick() {
            receiver.expire_unmatched(confirmed, &mut commands);
        }
    }

    /// A pre-spawn the server's entity matched, as its first confirmation tells, is the
    /// server's from then on: it leaves the unmatched ones, and gives up its signature, so a
    /// rollback's replay that pre-spawns it again takes the hash for a copy that expires
    /// unmatched (11-net-stack/replication.md, A matched pre-spawn is the server's entity).
    /// Replicon takes a signature removed while it receives off its map before the receive ends.
    ///
    /// The entity is read by its id, as a query would miss one a layer above disabled.
    fn cleanup_matched_pre_spawn(
        trigger: On<'_, '_, Add<ConfirmHistory>>,
        mut world: DeferredWorld<'_>,
    ) {
        let entity = trigger.entity;
        if !world.entity(entity).contains::<PreSpawned>() {
            return;
        }
        world
            .resource_mut::<PreSpawnedReceiver>()
            .forget_unmatched(entity);
        world.commands().entity(entity).remove::<Signature>();
    }
}
