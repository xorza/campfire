use bevy_ecs::entity::Entity;
use bevy_ecs::event::EntityEvent;

/// A container's riders are called out as its sale starts: each leaves at its container's exit
/// time, as Zero Hour's `OpenContain::onSelling` orders them out. Production, which sells it,
/// triggers it, and interaction, which holds the riders, observes it, so neither writes the
/// other's state (04-capabilities/interaction.md, A sold container lets its riders out). The
/// riders still inside as their container leaves the match go by interaction's leave callback.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RidersCalledOut {
    pub entity: Entity,
}
