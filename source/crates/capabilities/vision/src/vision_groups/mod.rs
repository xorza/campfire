use std::iter;

use campfire_values::{NameId, Relations, Team, TeamSet};

use crate::vision_grid::VisionGrid;

/// The match's vision groups: the teams that share vision, each group seeing as one. Derived
/// from the relations, never state: built again whenever they change.
#[derive(Debug, Default)]
pub(crate) struct VisionGroups {
    /// Each team's group, by team index.
    group_of: Vec<u8>,
    /// Each group's teams, groups numbered in the order of their lowest team.
    members: Vec<TeamSet>,
}

impl VisionGroups {
    /// Builds the groups of `teams` teams again from `relations`: two teams that share vision are
    /// of one group, and so are the teams either shares it with.
    pub(crate) fn rebuild(&mut self, teams: usize, relations: &Relations) {
        self.group_of.clear();
        self.members.clear();
        debug_assert!(teams <= Team::LIMIT, "teams fit their ids");
        let lowest = relations.vision_lowest();
        for (index, low) in (0..=u8::MAX).zip(lowest).take(teams) {
            let group = if low == index {
                self.members.push(TeamSet::NONE);
                u8::try_from(self.members.len() - 1).expect("groups fit u8")
            } else {
                self.group_of[usize::from(low)]
            };
            let members = &mut self.members[usize::from(group)];
            *members = members.with(Team::new(index));
            self.group_of.push(group);
        }
    }

    /// How many groups there are.
    pub(crate) const fn count(&self) -> usize {
        self.members.len()
    }

    /// The group of `team`.
    pub(crate) fn of(&self, team: Team) -> usize {
        usize::from(self.group_of[team.index()])
    }

    /// The groups of `teams`' teams.
    pub(crate) fn of_teams(&self, teams: TeamSet) -> GroupSet {
        (teams.iter()).fold(GroupSet::NONE, |groups, team| groups.with(self.of(team)))
    }

    /// The teams of group `group`.
    pub(crate) fn members(&self, group: usize) -> TeamSet {
        self.members[group]
    }
}

/// Vision groups, a bit each: groups number at most as many as a vision grid's teams do, 64.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GroupSet(u64);

const _: () = assert!(VisionGrid::MAX_TEAMS <= 64, "a group set holds every group");

impl GroupSet {
    pub(crate) const NONE: Self = Self(0);

    /// It and `group`.
    pub(crate) const fn with(self, group: usize) -> Self {
        debug_assert!(group < 64, "a group of a vision grid's teams");
        Self(self.0 | (1 << group))
    }

    /// It but `group`.
    pub(crate) const fn without(self, group: usize) -> Self {
        debug_assert!(group < 64, "a group of a vision grid's teams");
        Self(self.0 & !(1 << group))
    }

    /// Its groups, the lowest first.
    pub(crate) fn iter(self) -> impl Iterator<Item = usize> {
        let mut bits = self.0;
        iter::from_fn(move || {
            let group = bits.trailing_zeros();
            (bits != 0).then(|| {
                bits &= bits - 1;
                usize::try_from(group).expect("a u32 fits usize")
            })
        })
    }
}

#[cfg(test)]
mod tests;
