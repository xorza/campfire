use core::fmt::Debug;

use bevy_ecs::entity::MapEntities;
use bevy_ecs::prelude::*;

/// A hierarchy member that replicates as its `root`, which each descendant of a `Replicate` gets
/// but one under
/// [`DisableReplicateHierarchy`](crate::disable_replicate_hierarchy::DisableReplicateHierarchy).
#[derive(Component, Clone, MapEntities, Copy, PartialEq, Eq, Debug)]
#[relationship(relationship_target=ReplicateLikeChildren)]
pub struct ReplicateLike {
    #[entities]
    pub root: Entity,
}

/// Relationship target component associated with [`ReplicateLike`]
#[derive(Component, Debug)]
#[relationship_target(relationship=ReplicateLike, linked_spawn)]
pub struct ReplicateLikeChildren(Vec<Entity>);
