use bevy_ecs::entity::EntityHashSet;
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::prelude::*;
use bevy_ecs::world::DeferredWorld;
use bevy_replicon::client::confirm_history::ConfirmHistory;
use campfire_net_connection::{Client, Connected};
use campfire_net_core::NetTick;
use campfire_net_despawns::DespawnReplicated;
use campfire_net_replication::PreSpawned;
use campfire_net_replication::ReplicationReceiver;
use campfire_net_sync::InputTimelineSetup;
use campfire_net_timeline::LocalTimeline;
use campfire_net_timeline::LocalTimelineShift;
use campfire_net_timeline::Rollback;
use tracing::debug;

use crate::disable_rollback::DisableRollback;
use crate::locally_predicted::LocallyPredicted;
use crate::prediction_setup::PredictionSetup;
use crate::rollback_check::RollbackCheck;
use crate::rollback_kind::RollbackKind;

/// The entities this app spawned ahead of the server, and what a rollback does to each: the
/// ones its replay spawns again, and the ones it leaves alone. Each tick is the local
/// timeline's, and moves with it. The entities are this app's own, so the lists outlive a
/// connection.
#[derive(Resource, Debug, Default)]
pub(crate) struct ReplaySpawns {
    /// The entities a rollback despawns when they spawned after its tick, as its replay spawns
    /// them again: the locally predicted ones the simulation spawned and the pre-spawned ones no
    /// server entity matched yet, each once at its spawn tick, in tick order.
    despawn: Vec<(NetTick, Entity)>,
    /// The locally predicted entities rollbacks leave alone, each until its tick, the first one
    /// a rollback to which takes the entity again, in tick order.
    protected: Vec<(NetTick, Entity)>,
}

impl ReplaySpawns {
    /// Lists `entity`, which spawned at the simulated `tick`, for the rollbacks that despawn it,
    /// once, in tick order.
    pub(crate) fn list(&mut self, tick: NetTick, entity: Entity) {
        if self.despawn.iter().any(|&(_, listed)| listed == entity) {
            return;
        }
        let at = (self.despawn).partition_point(|(listed, _)| *listed <= tick);
        self.despawn.insert(at, (tick, entity));
    }

    /// Takes `entity`, despawned or matched to the server's, off the rollbacks' list.
    fn forget(&mut self, entity: Entity) {
        if let Some(at) = (self.despawn)
            .iter()
            .position(|&(_, listed)| listed == entity)
        {
            self.despawn.remove(at);
        }
    }

    /// Keeps `entity` out of the rollbacks to a tick before `until`.
    pub(crate) fn protect(&mut self, until: NetTick, entity: Entity) {
        let at = (self.protected).partition_point(|(listed, _)| *listed <= until);
        self.protected.insert(at, (until, entity));
    }

    /// Moves the ticks, which are the local timeline's, by the shift's whole ticks, as the
    /// prediction histories move (`LocalTimelineShift`'s contract), so a rollback compares ticks
    /// of one labelling.
    pub(crate) fn shift_with_local_timeline(
        trigger: On<'_, '_, LocalTimelineShift>,
        mut spawns: ResMut<'_, Self>,
    ) {
        let spawns = &mut *spawns;
        for (tick, _) in (spawns.despawn.iter_mut()).chain(&mut spawns.protected) {
            *tick = tick.offset(trigger.delta);
        }
    }

    /// Lists a receiver's new pre-spawned entity, one no server entity matched yet, for the
    /// rollbacks that despawn it: a pre-spawn is made in `FixedMain`, as its replay makes it again.
    pub(crate) fn list_pre_spawn(
        trigger: On<'_, '_, Add<PreSpawned>>,
        timeline: Res<'_, LocalTimeline>,
        unmatched: Query<'_, '_, (), (With<PreSpawned>, Without<ConfirmHistory>, Allow<Disabled>)>,
        receivers: Query<'_, '_, (), (With<Client>, With<Connected>, With<ReplicationReceiver>)>,
        mut spawns: ResMut<'_, Self>,
    ) {
        if receivers.is_empty() || !unmatched.contains(trigger.entity) {
            return;
        }
        if let Some(tick) = timeline.simulated_tick() {
            spawns.list(tick, trigger.entity);
        }
    }

    /// Lists a new locally predicted entity, where the app predicts: a replayed one for the
    /// rollbacks that despawn it, and a protected one for those that leave it alone. The entity
    /// is read by its id, as a query would miss a disabled one.
    pub(crate) fn list_locally_predicted(
        trigger: On<'_, '_, Add<LocallyPredicted>>,
        mut world: DeferredWorld<'_>,
    ) {
        if !world.contains_resource::<PredictionSetup>() {
            return;
        }
        let entity = trigger.entity;
        let locally_predicted = *world.get::<LocallyPredicted>(entity).unwrap();
        let timeline = world.resource::<LocalTimeline>();
        let (tick, simulated) = (timeline.tick(), timeline.simulated_tick());
        let mut spawns = world.resource_mut::<Self>();
        match locally_predicted {
            LocallyPredicted::Replayed => {
                let Some(simulated) = simulated else {
                    panic!(
                        "{entity:?} is locally predicted as replayed outside FixedMain, where no \
                         tick is simulated: a rollback despawns it, and its replay makes it again \
                         only in FixedMain"
                    );
                };
                spawns.list(simulated, entity);
            }
            LocallyPredicted::Protected { ticks } => {
                spawns.protect(tick.offset(i32::from(ticks)), entity);
            }
        }
    }

    /// Takes a pre-spawn the server's entity matched, as its first confirmation tells, off the
    /// rollbacks' list: it is the server's entity from then on, which no rollback despawns, as
    /// the server spawns it once and no replayed pre-spawn could match it again
    /// (11-net-stack/replication.md, A matched pre-spawn is the server's entity). The entity is
    /// read by its id, as a query would miss one a predicted despawn disabled.
    pub(crate) fn forget_matched(
        trigger: On<'_, '_, Add<ConfirmHistory>>,
        mut world: DeferredWorld<'_>,
    ) {
        if world.entity(trigger.entity).contains::<PreSpawned>() {
            world.resource_mut::<Self>().forget(trigger.entity);
        }
    }

    /// Takes a despawned entity off the rollbacks' list.
    pub(crate) fn forget_despawned(
        trigger: On<'_, '_, Despawn<(PreSpawned, LocallyPredicted)>>,
        mut spawns: ResMut<'_, Self>,
    ) {
        spawns.forget(trigger.entity);
    }

    /// At the start of a rollback, despawns the pre-spawned and locally predicted entities that
    /// spawned after its tick, which the replay spawns again, and sets which locally predicted
    /// entities the rollback leaves alone.
    ///
    /// The replay runs from the tick after the rollback's, so an entity that spawned there or
    /// later is despawned, but a protected one; the older ones stay listed until they leave the
    /// rollback window. A pre-spawn that is locally predicted too, and protected, is kept.
    ///
    /// An entity whose protection the rollback is at or past is rolled back again and leaves its
    /// list, and each remaining one is kept out of this rollback. A snapshot's rollback ends
    /// every protection: its caller deposited authoritative state at the rollback's tick for
    /// every entity, and one kept out of the restore would keep a prediction history that
    /// disagrees with the rest of the world.
    pub(crate) fn begin(
        rollback: Res<'_, Rollback>,
        check: Res<'_, RollbackCheck>,
        mut spawns: ResMut<'_, Self>,
        locally_predicted: Query<'_, '_, &LocallyPredicted>,
        mut left_alone: Local<'_, EntityHashSet>,
        mut commands: Commands<'_, '_>,
    ) {
        let rollback_tick = rollback.tick();
        let ends_protection = check.kind() == RollbackKind::Snapshot;
        let spawns = &mut *spawns;
        left_alone.clear();
        left_alone.extend(
            (spawns.protected.iter())
                .filter_map(|&(until, entity)| (until > rollback_tick).then_some(entity)),
        );
        let kept = |entity| {
            left_alone.contains(&entity)
                || (ends_protection
                    && locally_predicted.get(entity).is_ok_and(|predicted| {
                        matches!(predicted, LocallyPredicted::Protected { .. })
                    }))
        };
        let list = &mut spawns.despawn;
        let first_after = list.partition_point(|(spawn_tick, _)| *spawn_tick <= rollback_tick);
        let mut stays = first_after;
        for at in first_after..list.len() {
            let (spawn_tick, entity) = list[at];
            if kept(entity) {
                list[stays] = (spawn_tick, entity);
                stays += 1;
            } else if let Ok(mut despawned) = commands.get_entity(entity) {
                debug!(
                    ?entity,
                    ?rollback_tick,
                    "despawning an entity the rollback's replay spawns again"
                );
                despawned.queue_silenced(DespawnReplicated);
            }
        }
        list.truncate(stays);

        let ended = if ends_protection {
            spawns.protected.len()
        } else {
            (spawns.protected).partition_point(|(until, _)| *until <= rollback_tick)
        };
        for (_, entity) in spawns.protected.drain(..ended) {
            commands.entity(entity).try_remove::<DisableRollback>();
        }
        for &(_, entity) in &spawns.protected {
            commands.entity(entity).try_insert(DisableRollback);
        }
    }

    /// An entity that spawned before the oldest tick a rollback may restore can no longer be
    /// despawned by one, and leaves the list; one whose protection ends before that tick leaves
    /// its list too, rolled back again as the next rollback would leave it, as every rollback
    /// from then on is past its protection.
    pub(crate) fn prune(
        setup: Res<'_, PredictionSetup>,
        input_setup: Res<'_, InputTimelineSetup>,
        timeline: Res<'_, LocalTimeline>,
        mut spawns: ResMut<'_, Self>,
        mut commands: Commands<'_, '_>,
    ) {
        let oldest = setup.oldest_rollback_tick(timeline.tick(), &input_setup);
        let stale = (spawns.despawn).partition_point(|(spawn_tick, _)| *spawn_tick < oldest);
        if stale > 0 {
            spawns.despawn.drain(..stale);
        }
        let ended = (spawns.protected).partition_point(|(until, _)| *until < oldest);
        for (_, entity) in spawns.protected.drain(..ended) {
            // One that despawned since it spawned is no more to roll back.
            if let Ok(mut entity) = commands.get_entity(entity) {
                entity.try_remove::<DisableRollback>();
            }
        }
    }
}

#[cfg(test)]
impl ReplaySpawns {
    pub(crate) fn despawn(&self) -> &[(NetTick, Entity)] {
        &self.despawn
    }
}

#[cfg(test)]
mod tests;
