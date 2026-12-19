use std::sync::Arc;

use campfire_common::PlayerSlot;
use campfire_values::{Names, Team};

use crate::playing_teams::PlayingTeams;

/// The match's teams, in the manifest's order, the playing teams among them, those that may hold
/// a player, and each player's team by player slot. A team that holds no player, such as a MOBA's
/// camps, has only units. Package data, not state: the mode builds it, and the mode and the script
/// view share it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Teams {
    /// Every team's name, by team; shared with the script view.
    names: Arc<Names<Team>>,
    playing: PlayingTeams,
    /// Each player's team, by player slot.
    player_slots: Vec<Team>,
}

impl Teams {
    /// The teams named `names`, the match's declared table of them, each holding at most its
    /// `most` players, and the team of each player, by player slot, each one of `names`.
    pub fn new(
        names: Arc<Names<Team>>,
        most: impl IntoIterator<Item = u32>,
        player_slots: Vec<Team>,
    ) -> Self {
        let playing = PlayingTeams::of_most(most.into_iter().take(names.len()));
        for team in &player_slots {
            assert!(
                names.name(*team).is_some(),
                "a player slot's team is one of the match's"
            );
        }
        Self {
            names,
            playing,
            player_slots,
        }
    }

    /// The teams' names.
    pub const fn names(&self) -> &Arc<Names<Team>> {
        &self.names
    }

    /// How many teams the match holds.
    pub(crate) fn count(&self) -> usize {
        self.names.len()
    }

    /// The playing teams, in order.
    pub fn playing(&self) -> &[Team] {
        &self.playing.0
    }

    /// The team of player `player_slot`.
    pub fn of(&self, player_slot: PlayerSlot) -> Option<Team> {
        self.player_slots.get(player_slot.index()).copied()
    }

    /// Whether a unit of player `player_slot` may stand on `team`: its player's own, or one that
    /// holds no player, which regards the others apart from it; never another player's
    /// (04-capabilities/games.md, A unit stands on its player's team or on one of no player).
    pub fn fields(&self, player_slot: PlayerSlot, team: Team) -> bool {
        self.of(player_slot)
            .is_some_and(|own| own == team || !self.playing().contains(&team))
    }

    pub fn players(&self) -> u32 {
        u32::try_from(self.player_slots.len()).expect("players fit u32")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_plays_its_team_and_a_team_that_holds_none_does_not_play() {
        let team = Team::new;
        let names = Arc::new(Names::unique(["a", "camps", "b"]));
        let teams = Teams::new(names, [2, 0, 1], vec![team(0), team(2), team(0)]);
        let player_slots = [0, 1, 2].map(|player_slot| teams.of(PlayerSlot::new(player_slot)));
        assert_eq!(player_slots, [Some(team(0)), Some(team(2)), Some(team(0))]);
        assert_eq!(teams.of(PlayerSlot::new(3)), None);
        // A unit of player 1, of `b`, stands on `b` or on `camps`, which holds no player, not on
        // `a`; one of a player the match lacks on none.
        let fields =
            |player_slot| [0, 1, 2].map(|at| teams.fields(PlayerSlot::new(player_slot), team(at)));
        assert_eq!(fields(1), [false, true, true]);
        assert_eq!(fields(3), [false, false, false]);
        assert_eq!(teams.players(), 3);
        assert_eq!(teams.playing(), [team(0), team(2)]);
        assert_eq!(teams.count(), 3);
        let named = ["a", "b", "camps", "c"].map(|name| teams.names().named(name));
        assert_eq!(named, [Some(team(0)), Some(team(2)), Some(team(1)), None]);
        assert_eq!(teams.names().name(team(1)), Some("camps"));
        assert_eq!(teams.names().name(team(3)), None);
        assert!(Teams::default().playing().is_empty());
        // A battle royale's 100 one-player teams: player 99 on team 99, every team playing.
        let solo_names: Vec<String> = (0..100).map(|at| format!("solo{at}")).collect();
        let solo_table = Arc::new(Names::unique(solo_names.iter().map(String::as_str)));
        let solos = Teams::new(solo_table, [1; 100], (0..100).map(team).collect());
        assert_eq!(solos.of(PlayerSlot::new(99)), Some(team(99)));
        assert_eq!((solos.count(), solos.playing().len()), (100, 100));
    }

    #[test]
    #[should_panic(expected = "a player slot's team is one of the match's")]
    fn a_player_of_a_team_the_match_lacks_is_refused() {
        let names = Arc::new(Names::unique(["a"]));
        Teams::new(names, [1], vec![Team::new(1)]);
    }
}
