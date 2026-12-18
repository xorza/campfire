use campfire_common::PlayerSlot;
use campfire_values::Team;

/// Whose color a drawing wears: a player's, of a unit it owns, or a team's, of one no player does
/// (02-engine-core.md, Match colors in the one material).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wearer {
    Team(Team),
    Player(PlayerSlot),
}

impl Wearer {
    /// Whose color a unit of `team`, of the player `player_slot` if one owns it, wears.
    pub(crate) fn of(team: Team, player_slot: Option<PlayerSlot>) -> Self {
        player_slot.map_or(Self::Team(team), Self::Player)
    }
}
