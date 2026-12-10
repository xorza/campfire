use bevy_app::App;
use bevy_ecs::world::World;
use campfire_math::TickRate;
use campfire_net_replication::internals::ReplicationStack;
use campfire_net_stepper::StackLayer;
use campfire_net_sync::internals::SyncLayer;

use crate::fixtures::protocol::InterpolationProtocolPlugin;
use crate::interpolation_marker_plugin::InterpolationMarkerPlugin;
use crate::interpolation_plugins::InterpolationPlugins;
use crate::interpolation_registry_plugin::InterpolationRegistryPlugin;
use crate::interpolation_timeline::InterpolationTimeline;

/// The interpolation layer: its registry and markers on both sides and its systems on the
/// client, ready once the client's presentation timeline is synced.
#[derive(Debug, Clone, Copy, Default)]
pub struct InterpolationLayer;

/// Replication and sync with the interpolation layer.
pub type InterpolationStack = (ReplicationStack, SyncLayer, InterpolationLayer);

impl StackLayer for InterpolationLayer {
    fn shared(&self, app: &mut App, _: TickRate) {
        app.add_plugins((InterpolationMarkerPlugin, InterpolationRegistryPlugin));
    }

    fn client(&self, app: &mut App, _: usize) {
        app.add_plugins(InterpolationPlugins);
    }

    fn server(&self, _: &mut App) {}

    fn protocol(&self, app: &mut App) {
        app.add_plugins(InterpolationProtocolPlugin);
    }

    fn is_ready(&self, world: &World) -> bool {
        interpolation_timeline_is_synced(world)
    }
}

/// Returns whether the application-global presentation timeline is ready.
pub fn interpolation_timeline_is_synced(world: &World) -> bool {
    world
        .get_resource::<InterpolationTimeline>()
        .is_some_and(InterpolationTimeline::is_synced)
}

#[cfg(test)]
mod tests {
    use super::*;
    use campfire_net_stepper::Stepper;
    use campfire_net_stepper::StepperSetup;

    /// `init` returns once both of the client's timelines are synced.
    #[test]
    fn both_timelines_sync() {
        let stepper = Stepper::new(InterpolationStack::default(), StepperSetup::single());
        assert!(interpolation_timeline_is_synced(stepper.client_world(0)));
    }
}
