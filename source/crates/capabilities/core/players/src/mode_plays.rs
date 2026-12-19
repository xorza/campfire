use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::SimComponent;
use campfire_states::{NotSent, Replication};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::player::Player;

/// Marks a player the mode's script plays, `ctx.play_player`, as a mission's computer side is, on
/// its entity, for the rest of the match: production lists what its units may start, which the
/// mode reads (03-game-scripting.md, The mode reads what a player it plays may start).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub struct ModePlays;

impl SimComponent for ModePlays {
    const NAME: &'static str = "players.mode_plays";
    type Host = Player;

    // A mark, which holds nothing.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for ModePlays {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
