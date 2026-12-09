use bevy_ecs::entity::Entity;

use crate::gatherer::GatherOrder;

/// A gather order as its check leaves it: the worker, and its loop.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CheckedGather {
    pub(super) entity: Entity,
    pub(super) order: Option<GatherOrder>,
}
