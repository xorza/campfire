use bevy_ecs::prelude::*;
use bevy_replicon::shared::replication::registry::ctx::DespawnCtx;
use campfire_net_despawns::DespawnReplicated;
use tracing::debug;

use crate::confirmed_tick_map::ConfirmedTickMap;
use crate::delayed_despawn::DelayedDespawn;
use crate::interpolated::Interpolated;
use crate::interpolated_despawn::InterpolatedDespawn;

/// Replicon's despawn of a received entity. An interpolated entity, when interpolation delays
/// it, waits as [`DelayedDespawn`] for the interpolation timeline to reach the tick the server
/// despawned it at, unless the server shows it again before; one whose tick no confirmed tick
/// maps is despawned at once.
pub(crate) fn receive(ctx: &DespawnCtx, mut entity: EntityWorldMut<'_>) {
    let delays = entity.contains::<Interpolated>()
        && entity
            .world()
            .get_resource::<InterpolatedDespawn>()
            .is_some_and(|policy| matches!(policy, InterpolatedDespawn::AtInterpolationTick));
    if delays {
        let tick = entity
            .world()
            .get_resource::<ConfirmedTickMap>()
            .and_then(|confirmed_ticks| confirmed_ticks.message_tick(ctx.message_tick));
        if let Some(tick) = tick {
            entity.insert(DelayedDespawn::new(tick, ctx.message_tick));
            return;
        }
        debug!(
            entity = ?entity.id(),
            message_tick = ?ctx.message_tick,
            "despawning at once an interpolated entity whose despawn no confirmed tick maps"
        );
    }
    DespawnReplicated.apply(entity);
}

#[cfg(test)]
mod tests;
