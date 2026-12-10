use bevy_ecs::error;
use bevy_ecs::prelude::*;
use bevy_reflect::Reflect;
use bevy_replicon::prelude::Remote;
use campfire_net_core::NetTick;
use campfire_net_despawns::DespawnReplicated;
use campfire_net_replication::PreSpawned;
use campfire_net_replication::Predicted;
use campfire_net_sync::InputTimelineSetup;
use campfire_net_timeline::LocalTimeline;
use campfire_net_timeline::LocalTimelineShift;
use campfire_net_timeline::Rollback;
use tracing::trace;

use crate::locally_predicted::{LocalOnly, LocallyPredicted};
use crate::prediction_setup::PredictionSetup;

/// Disables a predicted entity that a prediction despawn removed, so that a rollback to before
/// `tick` can bring it back.
#[derive(Component, PartialEq, Eq, Debug, Reflect)]
#[reflect(Component)]
pub struct PredictionDespawned {
    /// NetTick at which the entity was prediction-despawned.
    ///
    /// A locally predicted entity is retained until this tick falls outside the effective
    /// rollback window, at which point the entity can be permanently reclaimed.
    pub tick: NetTick,
}

impl PredictionDespawned {
    /// Moves each despawn's tick, which is the local timeline's, by the shift's whole ticks, as
    /// the prediction histories move (`LocalTimelineShift`'s contract), so a rollback compares
    /// ticks of one labelling.
    pub(crate) fn shift_with_local_timeline(
        trigger: On<'_, '_, LocalTimelineShift>,
        mut despawned: Query<'_, '_, &mut Self>,
    ) {
        for mut despawned in &mut despawned {
            despawned.tick = despawned.tick.offset(trigger.delta);
        }
    }

    /// Before a rollback restores its state, brings back each predicted entity whose despawn the
    /// rollback undoes: one the server holds, as its authority wins, and one a prediction
    /// despawned after the rollback tick, as the replay predicts its despawn again. A locally
    /// predicted entity despawned at or before the tick was already gone there, and stays
    /// disabled.
    pub(crate) fn undo_for_rollback(
        mut commands: Commands<'_, '_>,
        rollback: Res<'_, Rollback>,
        query: Query<
            '_,
            '_,
            (Entity, &Self, Has<Remote>),
            (
                Allow<Self>,
                Or<(With<Predicted>, With<LocallyPredicted>, With<PreSpawned>)>,
            ),
        >,
    ) {
        for (entity, despawned, server_held) in &query {
            if server_held || despawned.tick > rollback.tick() {
                trace!(?entity, "a rollback undoes a predicted despawn");
                commands.entity(entity).try_remove::<Self>();
            }
        }
    }

    /// Despawns for good the entities this end alone holds once their despawn tick is before the
    /// oldest tick a rollback may restore, as no rollback brings them back from then on; one the
    /// server holds, or a pre-spawn, waits for confirmed replication.
    pub(crate) fn finalize_local(
        mut commands: Commands<'_, '_>,
        timeline: Res<'_, LocalTimeline>,
        prediction_setup: Res<'_, PredictionSetup>,
        input_setup: Res<'_, InputTimelineSetup>,
        query: Query<'_, '_, (Entity, &Self), (LocalOnly, Allow<Self>)>,
    ) {
        let oldest = prediction_setup.oldest_rollback_tick(timeline.tick(), &input_setup);
        for (entity, despawned) in &query {
            if despawned.tick < oldest {
                commands
                    .entity(entity)
                    .queue_handled(DespawnReplicated, error::warn);
            }
        }
    }
}

#[cfg(test)]
mod tests;
