use core::fmt::Debug;

use bevy_ecs::prelude::*;

#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub enum RollbackSystems {
    /// Decides whether this frame rolls back, and to which tick.
    Check,
    /// Despawns the pre-spawned and locally predicted entities that spawned after the rollback
    /// tick, which the replay spawns again, and re-enables the prediction-despawned entities the
    /// rollback brings back.
    RestoreDespawned,
    /// Restores each predicted component to its state at the rollback tick, and cuts its
    /// predicted history there.
    Prepare,
    /// Replays the ticks from the rollback tick to the current one.
    Rollback,
    /// Ends the rollback: starts each visual correction and removes the
    /// [`Rollback`](campfire_net_timeline::Rollback) resource.
    EndRollback,
    /// Decays each visual correction, from the value shown before the rollback to the corrected
    /// one.
    VisualCorrection,
}
