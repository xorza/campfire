use core::fmt::Debug;

use bevy_ecs::prelude::*;

/// When the `DisableReplicateHierarchy` marker component is added to an entity, we will stop
/// replicating their children.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DisableReplicateHierarchy;
