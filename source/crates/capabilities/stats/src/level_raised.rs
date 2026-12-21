use std::num::NonZeroU32;

use bevy_ecs::entity::Entity;
use bevy_ecs::event::EntityEvent;

/// A unit's level rises to `level`: the operation by which progression, which decides when it
/// changes, asks stats, which owns the level and observes it.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelRaised {
    pub entity: Entity,
    pub level: NonZeroU32,
}
