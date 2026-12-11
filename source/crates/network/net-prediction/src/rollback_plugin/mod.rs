use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use bevy_replicon::prelude::ClientSystems;
use campfire_net_frame_interpolation::FrameInterpolationSystems;
use campfire_net_replication::ReplicationSystems;
use campfire_net_sync::SyncSystems;
use campfire_net_timeline::Rollback;

use crate::prediction_counts::PredictionCounts;
use crate::prediction_despawned::PredictionDespawned;
use crate::prediction_hold::PredictionHold;
use crate::prediction_setup::PredictionSetup;
use crate::prediction_systems::PredictionSystems;
use crate::replay_spawns::ReplaySpawns;
use crate::rollback_check::RollbackCheck;
use crate::rollback_check_state::RollbackCheckState;
use crate::rollback_check_systems::RollbackCheckSystems;
use crate::rollback_replay::RollbackReplay;
use crate::rollback_systems::RollbackSystems;
use crate::tick_period_history::TickPeriodHistory;

/// Installs the rollback: its check, the restore of what it rolls back, and its replay.
#[derive(Debug)]
pub(crate) struct RollbackPlugin;

impl Plugin for RollbackPlugin {
    fn build(&self, app: &mut App) {
        // The other layers' resources come from their plugins: the connection's topology, and
        // replication's registries, confirmed ticks and pre-spawn receiver.
        app.init_resource::<RollbackCheckState>();
        app.init_resource::<RollbackCheck>();
        app.init_resource::<ReplaySpawns>();
        app.init_resource::<PredictionCounts>();
        app.init_resource::<TickPeriodHistory>();
        app.add_observer(TickPeriodHistory::shift_with_local_timeline);
        app.add_observer(ReplaySpawns::shift_with_local_timeline);
        app.add_observer(PredictionDespawned::shift_with_local_timeline);
        app.add_observer(ReplaySpawns::list_locally_predicted);
        app.add_observer(ReplaySpawns::list_pre_spawn);
        app.add_observer(ReplaySpawns::forget_matched);
        app.add_observer(ReplaySpawns::forget_despawned);
        app.add_systems(FixedPostUpdate, TickPeriodHistory::record_tick);
        app.add_systems(
            FixedLast,
            // A replay's ticks run in `PreUpdate`, outside the frame's loop, whose time they keep.
            PredictionHold::stop_loop
                .run_if(PredictionSetup::should_run)
                .run_if(not(Rollback::is_active)),
        );
        app.add_systems(
            PostUpdate,
            PredictionHold::hold
                .after(SyncSystems::Sync)
                .run_if(PredictionSetup::should_run),
        );

        app.configure_sets(
            PreUpdate,
            (
                RollbackSystems::Check,
                RollbackSystems::RestoreDespawned.run_if(Rollback::is_active),
                RollbackSystems::Prepare.run_if(Rollback::is_active),
                RollbackSystems::Rollback.run_if(Rollback::is_active),
                RollbackSystems::EndRollback.run_if(Rollback::is_active),
            )
                .chain()
                .in_set(PredictionSystems::Rollback),
        );
        app.configure_sets(
            PreUpdate,
            (
                RollbackCheckSystems::Begin,
                RollbackCheckSystems::Survey,
                RollbackCheckSystems::Decide,
                RollbackCheckSystems::Scan,
                RollbackCheckSystems::Finish,
            )
                .chain()
                .in_set(RollbackSystems::Check),
        );
        app.configure_sets(
            PreUpdate,
            RollbackSystems::Check.after(ReplicationSystems::Receive),
        );
        app.configure_sets(
            PostUpdate,
            // The correction offsets the visual the frame interpolation wrote.
            RollbackSystems::VisualCorrection
                .after(FrameInterpolationSystems::Interpolate)
                .in_set(PredictionSystems::All),
        );

        app.add_systems(
            PreUpdate,
            (
                RollbackCheckState::reset_on_topology_change
                    .before(ReplicationSystems::Receive)
                    .before(RollbackSystems::Check),
                // Replicon's receive drains the frame's packets.
                RollbackCheck::note_received
                    .after(ClientSystems::ReceivePackets)
                    .before(ClientSystems::Receive),
                RollbackCheck::begin.in_set(RollbackCheckSystems::Begin),
                RollbackCheck::decide.in_set(RollbackCheckSystems::Decide),
                RollbackCheck::end.in_set(RollbackCheckSystems::Finish),
                (ReplaySpawns::begin, PredictionDespawned::undo_for_rollback)
                    .chain()
                    .in_set(RollbackSystems::RestoreDespawned),
                RollbackReplay::run.in_set(RollbackSystems::Rollback),
                RollbackReplay::end.in_set(RollbackSystems::EndRollback),
                ReplaySpawns::prune
                    .after(RollbackSystems::EndRollback)
                    .in_set(PredictionSystems::Rollback),
            ),
        );
    }
}

#[cfg(test)]
mod tests;
