use core::fmt::Debug;

use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::prelude::*;
use bevy_ecs::world::DeferredWorld;
use campfire_net_replication::{PreSpawned, Predicted};
use campfire_net_timeline::LocalTimeline;

use crate::prediction_setup::PredictionSetup;
use crate::rollback_check_state::RollbackCheckState;

/// A locally predicted entity that this end alone holds: no server replicates it and no pre-spawn
/// waits for its match, so its own end decides when it goes (11-net-stack/replication.md, The
/// server alone ends a replicated entity's life on the receiver).
pub(crate) type LocalOnly = (
    With<LocallyPredicted>,
    Without<Predicted>,
    Without<PreSpawned>,
);

/// A predicted entity whose state never triggers a rollback, as a projectile the client's own
/// input fires, which a rollback still returns to its predicted history. Its kind says what a
/// rollback to before its spawn does with it.
#[derive(Component, PartialEq, Eq, Debug, Clone, Copy)]
#[component(on_add = LocallyPredicted::on_add)]
pub enum LocallyPredicted {
    /// Spawned by the simulation of a tick, as by a `Shoot` input: a rollback to before its tick
    /// despawns it, and the replay spawns it again. Only `FixedMain` is replayed, so one added
    /// outside it where the app predicts panics, as a receiver's pre-spawn does.
    Replayed,
    /// A one-off spawn no replay makes again, as one an event outside the simulation makes:
    /// rollbacks to before `ticks` ticks after its spawn leave it alone, neither despawned nor
    /// restored nor simulated again.
    ///
    /// This protects only the entity's lifecycle. It does not create missing component histories
    /// or global rollback resources, such as a physics engine's spatial-query history.
    Protected { ticks: u8 },
}

impl LocallyPredicted {
    /// Whether `entity` is one `LocalOnly` matches.
    pub(crate) fn is_local_only(entity: EntityRef<'_>) -> bool {
        entity.contains::<Self>()
            && !entity.contains::<Predicted>()
            && !entity.contains::<PreSpawned>()
    }

    fn on_add(mut world: DeferredWorld<'_>, context: HookContext) {
        let locally_predicted = *world.get::<Self>(context.entity).unwrap();
        let timeline = world.resource::<LocalTimeline>();
        let (tick, simulated) = (timeline.tick(), timeline.simulated_tick());
        if !world.contains_resource::<PredictionSetup>() {
            return;
        }
        let Some(mut check_state) = world.get_resource_mut::<RollbackCheckState>() else {
            return;
        };
        match locally_predicted {
            Self::Replayed => {
                assert!(
                    simulated.is_some(),
                    "{:?} is locally predicted as replayed outside FixedMain, where no tick is \
                     simulated: a rollback despawns it, and its replay makes it again only in \
                     FixedMain",
                    context.entity
                );
                check_state.list_replayed(simulated.unwrap(), context.entity);
            }
            Self::Protected { ticks } => {
                let tick = tick + i32::from(ticks);
                // The list stays in tick order, which a rollback splits by tick.
                let entries = &mut check_state.local_skip_despawn;
                let at = entries.partition_point(|(entry_tick, _)| *entry_tick <= tick);
                entries.insert(at, (tick, context.entity));
            }
        }
    }
}
