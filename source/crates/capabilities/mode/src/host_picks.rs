use campfire_common::PlayerSlot;

use crate::error::HostPickError;
use crate::map_player_data::MapPlayerData;
use crate::mode_data::ModeData;
use crate::option_picks::OptionPicks;
use crate::player_slot_pick::PlayerSlotPick;
use crate::player_slot_picks::PlayerSlotPicks;
use crate::slot_teams::SlotTeams;
use crate::team_manifest::TeamManifest;
use crate::team_pick::TeamPick;

/// What a session's host picked of its mode: a value of each option, a value of each choice of
/// listed values for each player slot, and each player slot's team (08-sessions.md, The host
/// picks, and the terms record the pick; 08-sessions.md, The terms hold each player slot's picks;
/// 08-sessions.md, A player slot's team is the host's pick).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostPicks {
    pub options: OptionPicks,
    pub player_slots: PlayerSlotPicks,
    pub teams: SlotTeams,
}

impl HostPicks {
    /// The default of each of the options of `data`, and no player slot's pick of its choices or
    /// its team, for `player_slots` player slots.
    pub fn defaults(data: &ModeData, player_slots: usize) -> Self {
        Self {
            options: OptionPicks::defaults(&data.options),
            player_slots: PlayerSlotPicks::none(&data.choices, player_slots),
            teams: SlotTeams::none(player_slots),
        }
    }

    /// The picks of a session on a map of `players`, each its player slot's: the default of each
    /// of the options of `data`, and each player's picks of its choices and its team among
    /// `teams` (campaign.md, A map declares its players); an error for a pick or a team the mode
    /// does not offer.
    pub fn of_map(
        data: &ModeData,
        teams: &[TeamManifest],
        players: &[MapPlayerData],
    ) -> Result<Self, HostPickError> {
        let slots = (0..).map(PlayerSlot::new).zip(players);
        let mut picks = Vec::new();
        let mut team_picks = Vec::with_capacity(players.len());
        for (player_slot, player) in slots {
            picks.extend(player.picks.iter().map(|(choice, value)| PlayerSlotPick {
                player_slot,
                choice: choice.clone(),
                value: value.clone(),
            }));
            team_picks.push(TeamPick {
                player_slot,
                team: player.team.clone(),
            });
        }
        Ok(Self {
            options: OptionPicks::defaults(&data.options),
            player_slots: PlayerSlotPicks::named(&data.choices, players.len(), &picks)?,
            teams: SlotTeams::named(teams, players.len(), &team_picks)?,
        })
    }
}
