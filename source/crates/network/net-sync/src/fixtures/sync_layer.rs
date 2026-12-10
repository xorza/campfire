use core::time::Duration;

use bevy_app::App;
use bevy_ecs::lifecycle::Add;
use bevy_ecs::observer::On;
use bevy_ecs::system::Query;
use bevy_ecs::world::World;
use campfire_math::TickRate;
use campfire_net_stepper::StackLayer;
use campfire_net_transport::Transport;
use campfire_net_transport::internals::TransportStack;

use crate::client_sync_plugins::ClientSyncPlugins;
use crate::link_estimator::LinkEstimator;
use crate::link_estimator_setup::LinkEstimatorSetup;
use crate::local_timeline_sync::LocalTimelineSync;
use crate::sync_plugins::SyncPlugins;

/// The sync layer at a test's pace, ready once the client's input timeline is synced: each
/// estimator takes every sample and each transport sends its tick in every frame it sends nothing
/// else, so a client syncs in a few frames. The full stack keeps production's pace, a sample and
/// a heartbeat every 100 ms.
#[derive(Debug, Clone, Copy, Default)]
pub struct SyncLayer;

/// The transport's stack with the sync layer.
pub type SyncStack = (TransportStack, SyncLayer);

impl SyncLayer {
    fn sample_each_frame(
        added: On<'_, '_, Add<LinkEstimator>>,
        mut estimators: Query<'_, '_, &mut LinkEstimator>,
    ) {
        let mut estimator = estimators
            .get_mut(added.entity)
            .expect("the estimator added");
        *estimator = LinkEstimator::new(LinkEstimatorSetup {
            sample_interval: Duration::ZERO,
            ..LinkEstimatorSetup::default()
        });
    }

    fn beat_each_frame(
        added: On<'_, '_, Add<Transport>>,
        mut transports: Query<'_, '_, &mut Transport>,
    ) {
        let mut transport = transports
            .get_mut(added.entity)
            .expect("the transport added");
        transport.set_heartbeat(Duration::ZERO);
    }
}

impl StackLayer for SyncLayer {
    fn shared(&self, app: &mut App, _: TickRate) {
        app.add_plugins(SyncPlugins);
        app.add_observer(Self::sample_each_frame);
        app.add_observer(Self::beat_each_frame);
    }

    fn client(&self, app: &mut App, _: usize) {
        app.add_plugins(ClientSyncPlugins);
    }

    fn server(&self, _: &mut App) {}

    fn protocol(&self, _: &mut App) {}

    fn is_ready(&self, world: &World) -> bool {
        input_timeline_is_synced(world)
    }
}

/// Returns whether the application-global local timeline synchronization is ready.
pub fn input_timeline_is_synced(world: &World) -> bool {
    world
        .get_resource::<LocalTimelineSync>()
        .is_some_and(LocalTimelineSync::is_synced)
}

#[cfg(test)]
mod tests {
    use super::*;
    use campfire_net_stepper::Stepper;
    use campfire_net_stepper::StepperSetup;

    /// `init` returns once the client's input timeline is synced.
    #[test]
    fn the_client_syncs() {
        let stepper = Stepper::new(SyncStack::default(), StepperSetup::single());
        assert!(input_timeline_is_synced(stepper.client_world(0)));
    }
}
