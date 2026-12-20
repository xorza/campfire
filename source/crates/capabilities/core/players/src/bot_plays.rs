use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::With;
use bevy_ecs::system::{Commands, Query, Res};
use bevy_ecs::world::World;
use campfire_sim::{PlayerSlotEventKind, SimComponent, TickInputs};
use campfire_states::{Replication, SentOnInsert};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::player::Player;

/// Marks a player whose player slot a bot plays, on its entity: a bot held it as the match
/// started, and no player took it since, as a join takes a bot's player slot and nothing gives one
/// back (03-game-scripting.md, A bot's money is the mode's to give). It is sent to every client,
/// as who plays each player is the match's public state, which a client's routes read
/// (04-capabilities/navigation.md, A person's routes stay in the play area).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub(crate) struct BotPlays;

impl BotPlays {
    /// Takes the mark of each player whose player slot a player joined in this tick, before its
    /// inputs apply, as the join is the log's first entry of the slot's new holder.
    pub(crate) fn take_joined(
        inputs: Res<'_, TickInputs>,
        players: Query<'_, '_, (Entity, &Player), With<Self>>,
        mut commands: Commands<'_, '_>,
    ) {
        let joined = (inputs.player_slot_events().iter())
            .filter(|event| event.kind == PlayerSlotEventKind::Joined);
        for event in joined {
            for (entity, player) in &players {
                if player.player_slot() == event.player_slot {
                    commands.entity(entity).remove::<Self>();
                }
            }
        }
    }
}

impl SimComponent for BotPlays {
    const NAME: &'static str = "players.bot_plays";
    type Host = Player;

    // A mark, which holds nothing.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for BotPlays {
    const KIND: DataKind = DataKind::Match;
    type Sending = SentOnInsert;
}
