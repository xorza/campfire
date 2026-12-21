use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_names::{MatchNames, Teams};
use campfire_players::PlayersWorld;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnce};
use campfire_units::MatchEntity;
use campfire_values::NameId;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::tallies::Tallies;
use crate::tally_book::{Counts, TallyBook};
use crate::tally_id::TallyId;

/// Each player slot's tallies and score at the match's end, on the match's entity, which every
/// client receives with the end (04-capabilities/games.md, The tallies are the server's until the end). A
/// score sums each tally's count times its worth, up to the most an `i64` holds. Immutable: a
/// match ends once.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub struct MatchTallies {
    /// By player slot, then by tally.
    counts: Box<[i64]>,
    /// By player slot, one at least.
    scores: Box<[i64]>,
    /// Whether the end shows each score, by player slot.
    shown: Box<[bool]>,
}

impl MatchTallies {
    /// The tallies of each player of `world` as the match ends; none in a mode of none.
    pub(crate) fn of(world: &World) -> Option<Self> {
        let book = world
            .get_resource::<TallyBook>()
            .filter(|book| !book.is_empty())?;
        let tallies = world.resource::<Tallies>();
        let players = world
            .resource::<MatchNames>()
            .teams()
            .map_or(0, Teams::players);
        let (mut counts, mut scores, mut shown) = (Vec::new(), Vec::new(), Vec::new());
        for player_slot in (0..players).map(PlayerSlot::new) {
            let resources = world.player_resources(player_slot);
            let mut score = 0_i64;
            for (tally, spec) in book.iter().enumerate() {
                let count = match &spec.counts {
                    Counts::Earned { resource, from } => resources.map_or(0, |resources| {
                        from.iter().fold(0_i64, |sum, &kind| {
                            sum.saturating_add(resources.gained(*resource, kind))
                        })
                    }),
                    Counts::Made(_) | Counts::Lost(_) | Counts::Killed(_) => {
                        tallies.count(book.len(), player_slot, tally)
                    }
                };
                counts.push(count);
                score = score.saturating_add(count.saturating_mul(i64::from(spec.score)));
            }
            scores.push(score);
            shown.push(tallies.shows(player_slot));
        }
        assert!(!scores.is_empty(), "a match holds a player at least");
        Some(Self {
            counts: counts.into_boxed_slice(),
            scores: scores.into_boxed_slice(),
            shown: shown.into_boxed_slice(),
        })
    }

    /// How many player slots it holds.
    pub fn player_slots(&self) -> usize {
        self.scores.len()
    }

    /// The score of player `player_slot`.
    pub fn score(&self, player_slot: PlayerSlot) -> i64 {
        self.scores[player_slot.index()]
    }

    /// Whether the end shows the score of player `player_slot`, which the mode's script may leave
    /// out (04-capabilities/games.md, A player's score may be left out).
    pub fn shows(&self, player_slot: PlayerSlot) -> bool {
        self.shown[player_slot.index()]
    }

    /// The count of player `player_slot` of `tally`.
    pub fn count(&self, player_slot: PlayerSlot, tally: TallyId) -> i64 {
        let width = self.counts.len() / self.scores.len();
        assert!(tally.index() < width, "a tally of the mode's");
        self.counts[player_slot.index() * width + tally.index()]
    }
}

impl SimComponent for MatchTallies {
    const NAME: &'static str = "mode.match_tallies";
    type Host = MatchEntity;

    // A row of each player of the match, one at least, of each of the mode's tallies.
    fn check(&self, world: &World, _: Entity) -> bool {
        let names = world.resource::<MatchNames>();
        let players = names.teams().map_or(0, Teams::players);
        !self.scores.is_empty()
            && usize::try_from(players).is_ok_and(|players| players == self.scores.len())
            && self.shown.len() == self.scores.len()
            && self.counts.len() == self.scores.len() * names.count::<TallyId>()
    }
}

impl Replication for MatchTallies {
    const KIND: DataKind = DataKind::Match;
    type Sending = SentOnce;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::match_tallies::MatchTallies;

    impl MatchTallies {
        /// A match of one tally at its end, a row of `rows` a player slot: its count of the tally,
        /// which is its score, and whether the end shows it.
        pub fn of_rows(rows: &[(i64, bool)]) -> Self {
            let counts: Box<[i64]> = rows.iter().map(|&(count, _)| count).collect();
            Self {
                scores: counts.clone(),
                counts,
                shown: rows.iter().map(|&(_, shown)| shown).collect(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_common::PlayerSlot;

    use crate::match_tallies::MatchTallies;
    use crate::tally_id::TallyId;
    use campfire_values::NameId;

    #[test]
    fn a_count_is_found_by_its_player_slot_and_its_tally() {
        // Two players of three tallies: the first's 1, 2, 3, the second's 4, 5, 6.
        let tallies = MatchTallies {
            counts: Box::new([1, 2, 3, 4, 5, 6]),
            scores: Box::new([10, 20]),
            shown: Box::new([true, false]),
        };
        assert_eq!(tallies.player_slots(), 2);
        assert_eq!(tallies.count(PlayerSlot::new(1), TallyId::at(0)), 4);
        assert_eq!(tallies.count(PlayerSlot::new(0), TallyId::at(2)), 3);
        assert_eq!(tallies.score(PlayerSlot::new(1)), 20);
        assert_eq!(
            [0, 1].map(|at| tallies.shows(PlayerSlot::new(at))),
            [true, false]
        );
    }
}
