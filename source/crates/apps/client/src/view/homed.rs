use bevy::ecs::resource::Resource;

/// Marks the player's camera put over its first unit, once, or standing where a replayed report's
/// stood or a scene put it.
#[derive(Resource, Debug)]
pub(crate) struct Homed;
