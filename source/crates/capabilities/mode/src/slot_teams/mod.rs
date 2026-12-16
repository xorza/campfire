use campfire_common::PlayerSlot;
use campfire_values::Team;

use crate::error::TeamPickError;
use crate::team_manifest::TeamManifest;
use crate::team_pick::TeamPick;

/// The team a session's host picked for each player slot, by its place among the mode's teams,
/// `NONE` where it picked none, player slot by player slot (08-sessions.md, A player slot's team
/// is the host's pick). Only its constructors make one, so each place is one of the mode's teams
/// and every team holds no more than its most, with the player slots of no pick filled in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotTeams(Box<[u8]>);

impl SlotTeams {
    /// The place of no pick.
    pub const NONE: u8 = u8::MAX;

    /// No pick for any of `player_slots` player slots.
    pub fn none(player_slots: usize) -> Self {
        Self(vec![Self::NONE; player_slots].into())
    }

    /// The picks of `picks`, each of a player slot of `player_slots` by its team's name among
    /// `teams`, and no pick for the rest; an error for a player slot past `player_slots`, a team
    /// the mode lacks or one player slot picked twice, and as `checked` gives.
    pub fn named(
        teams: &[TeamManifest],
        player_slots: usize,
        picks: &[TeamPick],
    ) -> Result<Self, TeamPickError> {
        let mut places = Self::none(player_slots);
        for TeamPick { player_slot, team } in picks {
            let held = (places.0.get_mut(player_slot.index()))
                .ok_or(TeamPickError::PlayerSlot(*player_slot))?;
            let place = (teams.iter().position(|held| held.name == *team))
                .ok_or_else(|| TeamPickError::Unknown(team.clone()))?;
            if *held != Self::NONE {
                return Err(TeamPickError::Twice(*player_slot));
            }
            *held = u8::try_from(place).expect("a mode holds fewer teams than a byte's");
        }
        Self::checked(teams, player_slots, &places.0)
    }

    /// `places`, as a session's terms carry them, the picks of `teams` for `player_slots` player
    /// slots; an error for another count than the player slots, a place past the teams, a team
    /// that holds more than its most, or a player slot of no pick that finds no team with room.
    pub fn checked(
        teams: &[TeamManifest],
        player_slots: usize,
        places: &[u8],
    ) -> Result<Self, TeamPickError> {
        if places.len() != player_slots {
            return Err(TeamPickError::Count {
                given: places.len(),
                expected: player_slots,
            });
        }
        let checked = Self(places.into());
        checked.teams(teams)?;
        Ok(checked)
    }

    /// The places, as a session's terms carry them.
    pub fn places(&self) -> &[u8] {
        &self.0
    }

    /// Each player slot's team among `teams`, player slot by player slot: its pick, or else the
    /// first team in their order that holds fewer players than its `player_slots`, its picked
    /// players counted (08-sessions.md, An unpicked player slot fills the teams in order); an error
    /// as `checked` gives.
    pub fn teams(&self, teams: &[TeamManifest]) -> Result<Vec<Team>, TeamPickError> {
        let mut held = vec![0_u32; teams.len()];
        for (player_slot, &place) in (0..).map(PlayerSlot::new).zip(&self.0) {
            if place == Self::NONE {
                continue;
            }
            let count = (held.get_mut(usize::from(place)))
                .ok_or(TeamPickError::Place { player_slot, place })?;
            *count += 1;
        }
        let mut placed = Vec::with_capacity(self.0.len());
        for (player_slot, &place) in (0..).map(PlayerSlot::new).zip(&self.0) {
            let at = if place == Self::NONE {
                let free = teams
                    .iter()
                    .zip(&held)
                    .position(|(team, &count)| count < team.player_slots);
                let at = free.ok_or(TeamPickError::Full(player_slot))?;
                held[at] += 1;
                at
            } else {
                usize::from(place)
            };
            placed.push(Team::new(u8::try_from(at).expect("a team's place fits u8")));
        }
        for (team, &count) in teams.iter().zip(&held) {
            if count > team.most() {
                let (team, most) = (team.name.clone(), team.most());
                return Err(TeamPickError::Most { team, most });
            }
        }
        Ok(placed)
    }
}

#[cfg(test)]
mod tests;
