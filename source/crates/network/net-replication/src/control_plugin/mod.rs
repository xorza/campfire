use bevy_app::{App, Plugin};
use bevy_replicon::prelude::AppVisibilityExt;
use bevy_replicon::server::visibility::registry::FilterRegistry;
use bevy_replicon::shared::replication::registry::ReplicationRegistry;

use crate::controlled_by::ControlledBy;

/// The server's side of [`ControlledBy`]: its marker shows on the link that controls the entity,
/// and an entity of a `Link` lifetime goes with its link. A server whose entities name a
/// controlling link adds it, with its one of Replicon's scopes.
#[derive(Debug, Default)]
pub struct ControlPlugin;

impl Plugin for ControlPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FilterRegistry>()
            .init_resource::<ReplicationRegistry>();
        // ControlledSend is registered in SharedComponentRegistrationPlugin
        // so its wire ID and custom Controlled receive behavior match.
        app.add_visibility_filter::<ControlledBy>();
        app.add_observer(ControlledBy::end_with_link);
    }
}

#[cfg(test)]
mod tests;
