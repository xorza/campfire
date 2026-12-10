use bevy::ecs::schedule::SystemSet;

/// The systems that place the drawings, which the HUD and the pointer read after.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ViewSystems;

/// The systems of `ViewSystems` that give the new units, projectiles and areas their drawings,
/// before the drawings move.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct DrawSystems;
