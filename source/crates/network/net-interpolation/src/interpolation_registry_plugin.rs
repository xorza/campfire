use bevy_app::{App, Plugin};

use crate::interpolation_holders::InterpolationHolders;
use crate::interpolation_registry::{self, InterpolationRegistry};

/// Holds the interpolation registry, which a shared protocol registers into on both sides, and
/// builds and seals it once the plugins are built: an app that holds the delayed pipeline's
/// holders, a client's, installs each rule's systems, and one that does not installs none.
#[derive(Debug, Default)]
pub struct InterpolationRegistryPlugin;

impl Plugin for InterpolationRegistryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InterpolationRegistry>();
    }

    fn finish(&self, app: &mut App) {
        let runs_pipeline = app.world().contains_resource::<InterpolationHolders>();
        interpolation_registry::finish(app, runs_pipeline);
    }
}
