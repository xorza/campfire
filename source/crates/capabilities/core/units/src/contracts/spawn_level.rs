use bevy_ecs::component::Component;

use crate::contracts::track_levels::TrackLevel;

/// The level a unit spawns at on one track at least, as a spawn that inherits its maker's level
/// gives it: the actions, which spawn it, mark it, and progression's spawn callback grants the
/// level and takes the mark, so neither writes the other's state (04-capabilities/actions.md, A
/// spawn may take its maker's level). Never state: it lives only within its unit's spawn.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[component(storage = "SparseSet")]
pub struct SpawnLevel(pub TrackLevel);
