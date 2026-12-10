use bevy_app::App;
use bevy_ecs::world::World;
use campfire_math::TickRate;
use campfire_net_frame_interpolation::FrameRegistryPlugin;
use campfire_net_interpolation::internals::InterpolationStack;
use campfire_net_stepper::StackLayer;

use crate::fixtures::protocol::PredictionProtocolPlugin;
use crate::prediction_marker_plugin::PredictionMarkerPlugin;
use crate::prediction_plugins::PredictionPlugins;
use crate::prediction_registry_plugin::PredictionRegistryPlugin;
use crate::prediction_setup::PredictionSetup;

/// The prediction layer: its markers and registries on both sides, as the stack's plugin groups
/// add them, and prediction and rollback on the client.
#[derive(Debug, Clone, Copy, Default)]
pub struct PredictionLayer;

/// Interpolation's stack with the prediction layer.
pub type PredictionStack = (InterpolationStack, PredictionLayer);

impl StackLayer for PredictionLayer {
    fn shared(&self, app: &mut App, _: TickRate) {
        app.add_plugins((
            PredictionMarkerPlugin,
            FrameRegistryPlugin,
            PredictionRegistryPlugin,
        ));
    }

    fn client(&self, app: &mut App, _: usize) {
        app.add_plugins(PredictionPlugins);
        app.insert_resource(PredictionSetup::default());
    }

    fn server(&self, _: &mut App) {}

    fn protocol(&self, app: &mut App) {
        app.add_plugins(PredictionProtocolPlugin);
    }

    fn is_ready(&self, _: &World) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use campfire_net_stepper::Stepper;
    use campfire_net_stepper::StepperSetup;

    /// The client connects and syncs with prediction on, its app holding the prediction setup.
    #[test]
    fn the_client_predicts_once_synced() {
        let stepper = Stepper::new(PredictionStack::default(), StepperSetup::single());
        assert!(
            stepper
                .client_world(0)
                .contains_resource::<PredictionSetup>()
        );
    }
}
