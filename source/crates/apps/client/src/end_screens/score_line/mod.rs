use core::cmp::Reverse;

use campfire_client_files::ScoreSides;
use campfire_common::{DeclaredName, PlayerSlot};
use campfire_values::{Relation, TextId};

/// A line of the score screen: the players whose counts it sums, in their slots' order, one at
/// least, and its name, none for one named by its player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ScoreLine {
    pub(super) name: Option<TextId>,
    pub(super) players: Vec<PlayerSlot>,
}

/// A player the score screen shows, and its score.
#[derive(Debug, Clone, Copy)]
pub(super) struct ScoredPlayer {
    pub(super) player_slot: PlayerSlot,
    pub(super) score: i64,
}

/// A player a side may sum: how the client's own player's team regards its team, and its pick.
#[derive(Debug, Clone, Copy)]
pub(super) struct SidePlayer<'a> {
    pub(super) player_slot: PlayerSlot,
    pub(super) relation: Relation,
    pub(super) pick: &'a DeclaredName,
}

impl ScoreLine {
    /// A line of each of `players`, from the highest score; a tie keeps their order
    /// (04-capabilities/games.md, Rows go by score).
    pub(super) fn by_score(players: impl IntoIterator<Item = ScoredPlayer>) -> Vec<Self> {
        let mut players: Vec<_> = players.into_iter().collect();
        players.sort_by_key(|player| Reverse(player.score));
        let lines = players.iter().map(|player| Self {
            name: None,
            players: vec![player.player_slot],
        });
        lines.collect()
    }

    /// The line of `own`, then one of each group of `sides` that takes any of `others`
    /// (04-capabilities/games.md, A map's players are summed by side).
    pub(super) fn by_side(
        sides: &ScoreSides,
        own: PlayerSlot,
        others: &[SidePlayer<'_>],
    ) -> Vec<Self> {
        let mut lines = vec![Self {
            name: Some(sides.player().clone()),
            players: vec![own],
        }];
        for group in sides.groups() {
            let of_group = (others.iter())
                .filter(|other| other.relation == group.relation)
                .filter(|other| group.picks.contains(other.pick));
            let players: Vec<_> = of_group.map(|other| other.player_slot).collect();
            if !players.is_empty() {
                lines.push(Self {
                    name: Some(group.name.clone()),
                    players,
                });
            }
        }
        lines
    }

    /// Its last player, whose color and icon it shows.
    pub(super) fn last(&self) -> PlayerSlot {
        *self.players.last().expect("a line sums a player at least")
    }
}

#[cfg(test)]
mod tests;
