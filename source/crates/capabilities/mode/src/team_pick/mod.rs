use std::str::FromStr;

use campfire_common::{DeclaredName, PlayerSlot};

use crate::error::TeamPickTextError;

/// A host's pick of a player slot's team by the team's name, as `--team` writes it:
/// `player_slot=team` (08-sessions.md, A player slot's team is the host's pick). The mode's teams
/// check it as a session opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamPick {
    pub player_slot: PlayerSlot,
    pub team: DeclaredName,
}

impl FromStr for TeamPick {
    type Err = TeamPickTextError;

    fn from_str(text: &str) -> Result<Self, TeamPickTextError> {
        let (player_slot, team) = text.split_once('=').ok_or(TeamPickTextError::Form)?;
        let player_slot = player_slot
            .parse()
            .map(PlayerSlot::new)
            .map_err(|_| TeamPickTextError::PlayerSlot(player_slot.to_owned()))?;
        let team =
            DeclaredName::new(team).ok_or_else(|| TeamPickTextError::Team(team.to_owned()))?;
        Ok(Self { player_slot, team })
    }
}

#[cfg(test)]
mod tests;
