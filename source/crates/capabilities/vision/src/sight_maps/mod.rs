use std::ops::Range;

use campfire_geometry::RunChange;
use campfire_values::{Tag, TagSet, Team};

use crate::brush_map::Hidden;
use crate::sight_maps::counted_maps::CountedMaps;

mod counted_maps;

/// The cells each vision group sees, and those its detectors see: each cell counts the group's
/// sights on it, so a sight that moved counts only the cells it lost and gained
/// (04-capabilities/vision.md, A stage that costs what changed). A group has a detection map of
/// each tag its detectors select, or of every hidden unit, only once a unit of it detects so.
#[derive(Debug, Default)]
pub(crate) struct SightMaps {
    /// Each group's sight, by its number.
    revealed: CountedMaps,
    /// The sight of each team that a reveal showed cells its group does not share, in the order of
    /// `alone_teams`: a map once its first one counts.
    alone: CountedMaps,
    alone_teams: Vec<Team>,
    /// The detection maps, as their first detectors came: at most one for each group and each
    /// tag of the match or none.
    detection: Vec<DetectionMap>,
    detected: CountedMaps,
}

/// A group's detection of the hidden units of a tag, or of every hidden unit for none, and its
/// number among the detection maps.
#[derive(Debug, Clone, Copy)]
struct DetectionMap {
    group: usize,
    of: Option<Tag>,
    map: usize,
}

/// Whose look a look counts: its group's sight or its detection, `map`, but on none of the cells
/// its brush hides, `hidden`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Looker<'a> {
    pub(crate) group: usize,
    pub(crate) map: SightMap,
    pub(crate) hidden: Option<Hidden<'a>>,
}

/// A group's map a look counts on: its sight, or its detection of the hidden units of a tag, or
/// of every hidden unit for none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SightMap {
    Sight,
    Detection { of: Option<Tag> },
}

impl Looker<'_> {
    /// A reveal's: its group's sight alone, brush included.
    pub(crate) const fn reveal(group: usize) -> Self {
        Self {
            group,
            map: SightMap::Sight,
            hidden: None,
        }
    }
}

impl SightMaps {
    /// Empty maps of `cells` cells for `groups` groups, none detecting.
    pub(crate) fn reset(&mut self, cells: usize, groups: usize) {
        self.revealed.reset(cells, groups);
        self.alone.reset(cells, 0);
        self.alone_teams.clear();
        self.detection.clear();
        self.detected.reset(cells, 0);
    }

    /// Counts `looker`'s look on `cells`, a run that is not empty, once more when it `Gained`
    /// them and once less when it `Lost` them.
    #[inline]
    pub(crate) fn look(&mut self, looker: Looker<'_>, cells: Range<usize>, change: RunChange) {
        match looker.map {
            SightMap::Sight => self
                .revealed
                .count(looker.group, cells, looker.hidden, change),
            SightMap::Detection { of } => {
                let map = self.detection_map(looker.group, of);
                self.detected.count(map, cells, looker.hidden, change);
            }
        }
    }

    /// Counts a reveal on `cells`, a run that is not empty, for `team` alone, as `look` does.
    pub(crate) fn look_alone(&mut self, team: Team, cells: Range<usize>, change: RunChange) {
        let held = self.alone_teams.iter().position(|&held| held == team);
        let map = held.unwrap_or_else(|| {
            self.alone_teams.push(team);
            self.alone.push()
        });
        self.alone.count(map, cells, None, change);
    }

    /// Counts `looker`'s sight on each of `runs`, as `look` does.
    pub(crate) fn look_runs(
        &mut self,
        looker: Looker<'_>,
        runs: &[Range<usize>],
        change: RunChange,
    ) {
        for cells in runs {
            self.look(looker, cells.clone(), change);
        }
    }

    /// The number of `group`'s detection map of the hidden units of `of`, which it gets on its
    /// first detector of them.
    fn detection_map(&mut self, group: usize, of: Option<Tag>) -> usize {
        let held = self
            .detection
            .iter()
            .find(|held| (held.group, held.of) == (group, of));
        if let Some(held) = held {
            return held.map;
        }
        let map = self.detected.push();
        self.detection.push(DetectionMap { group, of, map });
        map
    }

    /// The words of the cells `group` sees.
    pub(crate) fn revealed(&self, group: usize) -> &[u64] {
        self.revealed.bits(group)
    }

    /// The words of the cells shown to `team` alone; none when no reveal showed it any.
    pub(crate) fn alone(&self, team: Team) -> Option<&[u64]> {
        let map = self.alone_teams.iter().position(|&held| held == team);
        map.map(|map| self.alone.bits(map))
    }

    /// The teams a reveal showed cells alone.
    pub(crate) fn alone_teams(&self) -> &[Team] {
        &self.alone_teams
    }

    /// Whether `group` sees a cell of `cells`, a run: with its sight, and for a unit its tags
    /// hide, `hidden`, its tags, with a detection of every hidden unit or of one of its tags on
    /// the same cell, as a detection shows only what its group sees (04-capabilities/vision.md, A
    /// detector has its own range; 04-capabilities/vision.md, A detector may detect mines alone).
    pub(crate) fn sees(&self, group: usize, cells: Range<usize>, hidden: Option<TagSet>) -> bool {
        self.sees_by(self.revealed.bits(group), group, cells, hidden)
    }

    /// Whether `team`, of `group`, sees a cell of `cells` by those shown to it alone, as `sees`.
    pub(crate) fn sees_alone(
        &self,
        (team, group): (Team, usize),
        cells: Range<usize>,
        hidden: Option<TagSet>,
    ) -> bool {
        let alone = self.alone(team);
        alone.is_some_and(|seen| self.sees_by(seen, group, cells, hidden))
    }

    /// Whether `seen`, a bitmap of cells, holds a cell of `cells`, one `group` detects `hidden` on.
    fn sees_by(
        &self,
        seen: &[u64],
        group: usize,
        cells: Range<usize>,
        hidden: Option<TagSet>,
    ) -> bool {
        let Some(tags) = hidden else {
            return counted_maps::any(seen, cells);
        };
        self.detection
            .iter()
            .filter(|held| held.group == group && held.of.is_none_or(|of| tags.contains(of)))
            .any(|held| self.detected.any_of(held.map, seen, cells.clone()))
    }
}

#[cfg(test)]
mod tests;
