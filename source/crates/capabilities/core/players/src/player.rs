use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_declarations::{EntityKind, KindAudience};
use campfire_names::MatchNames;
use campfire_sim::{KindMarker, SimComponent, StableId};
use campfire_states::{Replication, SentOnce};
use campfire_units::EntityKinds;
use campfire_values::Team;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// The entity of a player slot, of the player slot's named id, which holds the player's state that
/// clients receive (10-replication-audiences.md, The match and each player are entities).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable, on_add = EntityKinds::one)]
#[serde(transparent)]
pub struct Player(PlayerSlot);

impl Player {
    pub const fn new(player_slot: PlayerSlot) -> Self {
        Self(player_slot)
    }

    pub const fn player_slot(self) -> PlayerSlot {
        self.0
    }
}

impl KindMarker for Player {}

impl EntityKind for Player {
    const AUDIENCE: KindAudience = KindAudience::EveryPlayerSlot;
    const OWNER_PREDICTS: bool = false;
}

impl SimComponent for Player {
    const NAME: &'static str = "players.player";
    type Host = Self;

    // A player slot the session lacks has no place in the players' tables, and an id not the player
    // slot's would hide the player's state from where it is looked for; a team other than the one
    // its slot plays for would fill its sight by another team's, as vision reads the entity's;
    // and an entity is of one kind.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let names = world.resource::<MatchNames>();
        world.get::<StableId>(entity) == Some(&StableId::of_player(self.0))
            && world
                .get::<Team>(entity)
                .is_some_and(|&team| names.plays_for(self.0, team))
            && EntityKinds::is_alone(world, entity)
    }
}

impl Replication for Player {
    const KIND: DataKind = DataKind::Match;
    type Sending = SentOnce;
}
