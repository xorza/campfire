use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnce};
use campfire_values::Team;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::player::Player;

/// Marks a player whose player slot a player or a bot held as the match started, on its entity,
/// which spawns with it: a player slot open then has none, so a mode places nothing for it, as Zero
/// Hour places no start for an empty player slot (09-zero-hour.md, Eight teams, one player each by
/// default). A join or a leave after the start changes it not; the mode hears those by their hooks.
/// It is sent to every client, as who plays each player is the match's public state, which a
/// client's routes read (04-capabilities/navigation.md, A person's routes stay in the play area).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub(crate) struct HeldAtStart;

/// Who held a player slot as the match started: a player, a bot, or none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerSlotHolder {
    Player,
    Bot,
    Open,
}

/// A player slot as the match starts: its team, and who holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartingPlayerSlot {
    pub team: Team,
    pub holder: PlayerSlotHolder,
}

impl SimComponent for HeldAtStart {
    const NAME: &'static str = "players.held_at_start";
    type Host = Player;

    // A mark, which holds nothing.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for HeldAtStart {
    const KIND: DataKind = DataKind::Match;
    type Sending = SentOnce;
}
