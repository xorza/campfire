use campfire_values::Team;

/// The teams that may hold a player, in order: a match's, of which the load gives the books a
/// copy, as a book that prepares for them is built before the mode seats its players.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayingTeams(pub(crate) Box<[Team]>);

impl PlayingTeams {
    /// Those of the teams that hold at most `most` players each, by team: a team that may hold a
    /// player plays (04-capabilities/games.md, A team holds at most its most).
    pub fn of_most(most: impl IntoIterator<Item = u32>) -> Self {
        let teams = (0..=u8::MAX).map(Team::new).zip(most);
        let playing = teams.filter(|&(_, most)| most > 0).map(|(team, _)| team);
        Self(playing.collect())
    }

    pub fn iter(&self) -> impl Iterator<Item = Team> {
        self.0.iter().copied()
    }
}
