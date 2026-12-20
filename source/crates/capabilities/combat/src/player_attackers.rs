use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_players::{Player, PlayersWorld};
use campfire_sim::SimComponent;
use campfire_states::{NotSent, Replication};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// The players whose sides dealt damage to a player's units in the match, each once, by player
/// slot (04-capabilities/combat.md, A player keeps who attacked it). State, on the server alone.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlayerAttackers(Vec<PlayerSlot>);

impl PlayerAttackers {
    /// Whether `by`'s side dealt damage to one of the player's units.
    pub fn contains(&self, by: PlayerSlot) -> bool {
        self.0.binary_search(&by).is_ok()
    }

    /// The players, by player slot.
    pub fn iter(&self) -> impl Iterator<Item = PlayerSlot> {
        self.0.iter().copied()
    }

    /// Records in `world` that `by`'s side dealt damage to a unit of `player_slot`'s; nothing for
    /// a player the match lacks, or one that holds none, in a mode of no combat. It changes the
    /// player's entity once for each attacker.
    pub(crate) fn record(world: &mut World, player_slot: PlayerSlot, by: PlayerSlot) {
        let Some(player) = world.player_entity(player_slot) else {
            return;
        };
        let held = world
            .get::<Self>(player)
            .map(|held| held.0.binary_search(&by));
        if let Some(Err(at)) = held {
            let mut attackers = world.get_mut::<Self>(player).expect("held above");
            attackers.0.insert(at, by);
        }
    }
}

impl SimComponent for PlayerAttackers {
    const NAME: &'static str = "combat.player_attackers";
    type Host = Player;

    // Each player once, in order of player slot.
    fn check(&self, _: &World, _: Entity) -> bool {
        self.0.is_sorted_by(|a, b| a < b)
    }
}

impl Replication for PlayerAttackers {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
