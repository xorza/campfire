use crate::mode_data::ModeData;
use crate::option_picks::OptionPicks;
use crate::player_slot_picks::PlayerSlotPicks;
use crate::slot_teams::SlotTeams;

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
}
