use bevy_app::{App, Plugin};
use bevy_replicon::prelude::AppVisibilityExt;
use bevy_replicon::server::visibility::registry::FilterRegistry;
use bevy_replicon::shared::replication::registry::ReplicationRegistry;

use crate::interpolation_yield::InterpolationYield;
use crate::replication_target::InterpolatedSend;
use crate::replication_target::InterpolationTarget;
use crate::replication_target::PredictionTarget;
use crate::replication_target::ReplicationTarget;

/// The server's side of [`InterpolationTarget`]: its marker shows on the links it names, less
/// those the entity's prediction target names. A server whose entities name interpolation
/// targets adds it, with its two of Replicon's scopes (11-net-stack/replication.md, The stack
/// takes three of Replicon's 32 scopes and each optional plugin its own).
#[derive(Debug, Default)]
pub struct InterpolationTargetPlugin;

impl Plugin for InterpolationTargetPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FilterRegistry>()
            .init_resource::<ReplicationRegistry>();
        app.add_observer(ReplicationTarget::<InterpolatedSend>::on_remove);
        app.register_required_components_with::<PredictionTarget, InterpolationYield>(
            InterpolationYield::hiding_nothing,
        );
        app.add_observer(InterpolationYield::follow_prediction);
        app.add_observer(InterpolationYield::warn_on_interpolation);
        app.add_observer(InterpolationYield::leave_with_prediction);
        app.register_required_components::<InterpolationTarget, InterpolatedSend>();
        app.add_visibility_filter::<InterpolationTarget>();
        app.add_visibility_filter::<InterpolationYield>();
    }
}
