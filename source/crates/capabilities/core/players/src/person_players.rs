use bevy_ecs::query::{Allow, Has, With};
use bevy_ecs::system::{Query, Res, SystemParam};
use campfire_sim::{EntityIndex, StableId, Unpredicted};
use campfire_units::Owner;

use crate::bot_plays::BotPlays;
use crate::held_at_start::HeldAtStart;
use crate::mode_plays::ModePlays;
use crate::player::Player;

/// Which players a person plays, as every client receives it: one held as the match started that
/// no bot plays and the mode does not, as Zero Hour's player of no `PLAYER_COMPUTER` type
/// (04-capabilities/navigation.md, A person's routes stay in the play area).
#[derive(SystemParam, Debug)]
pub struct PersonPlayers<'w, 's> {
    index: Res<'w, EntityIndex>,
    players: Query<'w, 's, Holders, (With<Player>, Allow<Unpredicted>)>,
}

/// Whether a player was held as the match started, whether a bot plays it, and whether the mode
/// does.
type Holders = (Has<HeldAtStart>, Has<BotPlays>, Has<ModePlays>);

impl PersonPlayers<'_, '_> {
    /// Whether a person plays the player that owns a unit of `owner`: none plays a unit no player
    /// owns, nor one of a match whose players hold no entities.
    pub fn play(&self, owner: Option<&Owner>) -> bool {
        let found = owner.and_then(|owner| {
            let entity = self.index.get(StableId::of_player(owner.player_slot()))?;
            self.players.get(entity).ok()
        });
        found.is_some_and(|(held, bot, mode)| held && !bot && !mode)
    }
}
