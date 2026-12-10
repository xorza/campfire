use bevy_app::{App, Plugin, PostUpdate};
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::prelude::*;
use bevy_ecs::world::DeferredWorld;
use bevy_replicon::client::ClientSystems;
use bevy_replicon::client::confirm_history::ConfirmHistory;
use bevy_replicon::prelude::{ClientState, Signature};
use bevy_state::prelude::*;
use campfire_net_timeline::LocalTimeline;

use crate::confirmed_tick_map::ConfirmedTickMap;
use crate::pre_spawned::PreSpawned;
use crate::pre_spawned_receiver::PreSpawnedReceiver;
use crate::pre_spawned_systems::PreSpawnedSystems;

/// A client's bookkeeping of the entities it pre-spawns: each is listed as it is made, with a
/// link or without, leaves the list as its match comes or its `PreSpawned` goes, and is
/// despawned when the server's applied state reaches its tick unmatched, or the link ends
/// (11-net-stack/replication.md, An unmatched pre-spawn expires when the server's applied state
/// reaches its tick). A server holds none of it, and keeps the entities it pre-spawns.
#[derive(Debug, Default)]
pub(crate) struct PreSpawnedReceiverPlugin;

impl Plugin for PreSpawnedReceiverPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PreSpawnedReceiver>();
        app.configure_sets(PostUpdate, PreSpawnedSystems::CleanUp);
        app.add_observer(Self::list);
        app.add_observer(Self::forget_matched);
        app.add_observer(Self::forget_removed);
        app.add_systems(
            PostUpdate,
            Self::expire_unmatched.in_set(PreSpawnedSystems::CleanUp),
        );
        app.add_systems(
            OnExit(ClientState::Connected),
            Self::expire_all.in_set(ClientSystems::Reset),
        );
    }
}

impl PreSpawnedReceiverPlugin {
    /// Lists a new pre-spawn at the tick that simulates it, for its expiry and its rollbacks.
    /// One that came replicated, with its `ConfirmHistory`, is the server's and no candidate.
    fn list(
        trigger: On<'_, '_, Add<PreSpawned>>,
        timeline: Res<'_, LocalTimeline>,
        candidates: Query<'_, '_, &PreSpawned, (Without<ConfirmHistory>, Allow<Disabled>)>,
        mut receiver: ResMut<'_, PreSpawnedReceiver>,
    ) {
        let entity = trigger.entity;
        let Ok(pre_spawn) = candidates.get(entity) else {
            return;
        };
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
                candidates.get(other).ok().and_then(PreSpawned::hash) != pre_spawn.hash()
            }),
            "{entity:?} pre-spawns the hash {:#018x?}, which an unmatched pre-spawn holds \
             already: give each pre-spawn its own hash",
            pre_spawn.hash()
        );
        receiver.register_unmatched_entity(tick.unwrap(), entity);
    }

    /// A pre-spawn the server's entity matched, as its first confirmation tells, is the
    /// server's from then on: it leaves the unmatched ones, and gives up its signature, so a
    /// rollback's replay that pre-spawns it again takes the hash for a copy that expires
    /// unmatched (11-net-stack/replication.md, A matched pre-spawn is the server's entity).
    /// Replicon takes a signature removed while it receives off its map before the receive ends.
    ///
    /// The entity is read by its id, as a query would miss one a layer above disabled.
    fn forget_matched(trigger: On<'_, '_, Add<ConfirmHistory>>, mut world: DeferredWorld<'_>) {
        let entity = trigger.entity;
        if !world.entity(entity).contains::<PreSpawned>() {
            return;
        }
        world
            .resource_mut::<PreSpawnedReceiver>()
            .forget_unmatched(entity);
        world.commands().entity(entity).remove::<Signature>();
    }

    /// An entity whose `PreSpawned` goes, with the entity or alone, leaves the list.
    fn forget_removed(
        trigger: On<'_, '_, Remove<PreSpawned>>,
        mut receiver: ResMut<'_, PreSpawnedReceiver>,
    ) {
        receiver.forget_unmatched(trigger.entity);
    }

    /// Despawns the pre-spawned entities that the server state applied here reaches unmatched.
    /// Replicon applies a mutate message only once its update tick is applied, and it sends one
    /// each send, so the latest completed confirmed tick means that each entity the server
    /// spawned through its tick is here.
    fn expire_unmatched(
        confirmed_ticks: Res<'_, ConfirmedTickMap>,
        mut receiver: ResMut<'_, PreSpawnedReceiver>,
        mut commands: Commands<'_, '_>,
    ) {
        if let Some(confirmed) = confirmed_ticks.last_confirmed_tick() {
            receiver.expire_unmatched(confirmed, &mut commands);
        }
    }

    /// Despawns every unmatched pre-spawned entity as a link ends, with Replicon's reset: the
    /// server that would have matched them is gone, and a later link confirms other ticks.
    fn expire_all(mut receiver: ResMut<'_, PreSpawnedReceiver>, mut commands: Commands<'_, '_>) {
        receiver.expire_all(&mut commands);
    }
}
