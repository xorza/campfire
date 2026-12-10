use serde::{Deserialize, Serialize};

use crate::bits256::Bits256;
use crate::team::Team;

/// A set of teams, one bit each: a match holds at most `Team::LIMIT` teams.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TeamSet(Bits256);

impl TeamSet {
    pub const NONE: Self = Self(Bits256::NONE);
    pub const ALL: Self = Self(Bits256::ALL);

    #[must_use]
    pub const fn with(self, team: Team) -> Self {
        Self(self.0.with(team.get() as usize))
    }

    /// The teams in either set.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0.union(other.0))
    }

    /// The teams in both sets.
    #[must_use]
    pub const fn common(self, other: Self) -> Self {
        Self(self.0.common(other.0))
    }

    pub const fn contains(self, team: Team) -> bool {
        self.0.contains(team.get() as usize)
    }

    /// Its teams, in order.
    pub fn iter(self) -> impl Iterator<Item = Team> {
        self.0
            .iter()
            .map(|index| Team::new(u8::try_from(index).expect("a team's bit fits its index")))
    }
}

impl FromIterator<Team> for TeamSet {
    fn from_iter<I: IntoIterator<Item = Team>>(teams: I) -> Self {
        teams.into_iter().fold(Self::NONE, Self::with)
    }
}

impl<const N: usize> From<[Team; N]> for TeamSet {
    fn from(teams: [Team; N]) -> Self {
        teams.into_iter().collect()
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::team::Team;
    use crate::team_set::TeamSet;

    impl TeamSet {
        /// The set of `team` alone.
        pub const fn of(team: Team) -> Self {
            Self::NONE.with(team)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::NameId;

    #[test]
    fn a_union_holds_the_teams_of_either_set() {
        let [a, b, c, d] = [0, 1, 63, 255].map(Team::new);
        let union = TeamSet::of(a).union(TeamSet::of(c)).union(TeamSet::of(d));
        assert_eq!(
            [a, b, c, d].map(|team| union.contains(team)),
            [true, false, true, true]
        );
        assert!(!TeamSet::of(Team::new(64)).contains(Team::new(0)));
        assert_eq!(TeamSet::NONE.union(TeamSet::NONE), TeamSet::NONE);
        assert_eq!(union.union(TeamSet::ALL), TeamSet::ALL);
        assert_eq!(union.iter().collect::<Vec<_>>(), [a, c, d]);
        // The teams in both: `c`, of the words' last bit, and `d`, of the last word, not `a`
        // nor `b`, each in one set alone.
        let other = TeamSet::of(b).union(TeamSet::of(c)).union(TeamSet::of(d));
        assert_eq!(union.common(other).iter().collect::<Vec<_>>(), [c, d]);
        assert_eq!(union.common(TeamSet::NONE), TeamSet::NONE);
        assert_eq!(union.common(TeamSet::ALL), union);
        assert_eq!(TeamSet::NONE.iter().count(), 0);
        assert_eq!(TeamSet::ALL.iter().count(), Team::LIMIT);
    }
}
