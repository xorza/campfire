use std::num::NonZeroU32;
use std::ops::Range;
use std::slice;

use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_declarations::Cache;
use campfire_geometry::{BodyBox, Bounds, CellSpan, RunChange};
use campfire_math::{Num, Vec3};
use campfire_values::{Relations, Tag, TagSet, Team, TeamSet};

use crate::reveals::Reveals;
use crate::run_cache::RunCache;
use crate::sight_maps::{Looker, SightMap, SightMaps};
use crate::vision_grid::VisionGrid;
use crate::vision_groups::{GroupSet, VisionGroups};

/// The grid fog, kept between ticks: the vision groups, the maps of the cells each sees, each
/// seer's look as the last stage counted it, and the cells each box covers. `vision::see` drives
/// it over the match's units, a bench over a scene.
#[derive(Resource, Debug, Default)]
pub struct Fog {
    /// Whether it holds a Vision stage's sight, which a placement reads; a new or a restored
    /// match's fog holds none until it is filled.
    filled: bool,
    groups: VisionGroups,
    /// The cells of the play area, outside which no look counts
    /// (04-capabilities/vision.md, Sight ends at the play area's edge).
    area: CellSpan,
    maps: SightMaps,
    /// Each seer's look and its runs, by its slot, as the last stage counted them.
    looks: RunCache<SightKey>,
    /// Each detecting seer's detection and its runs, by its slot, as the last stage counted them.
    detections: RunCache<DetectKey>,
    /// Each shown seer's look for the other groups and its runs, by its slot, as the last stage
    /// counted them.
    shows: RunCache<SightKey>,
    /// Each spied seer's look for the groups that spy on it and its runs, by its slot, as the last
    /// stage counted them.
    spied: RunCache<SpiedKey>,
    /// The runs each counted reveal counted, reveal after reveal, kept until it ends.
    revealed: Vec<Revealed>,
    /// Where each counted reveal's runs end among `revealed`, in the reveals' order: the first
    /// of them, as the reveals are counted in the order made.
    reveal_ends: Vec<usize>,
    /// The cells each box covers, which only its place and shape decide.
    covers: RunCache<Covering>,
    /// The half widths of a disc of cells, a buffer kept between looks.
    widths: Vec<u32>,
}

/// One unit's sight, as a stage takes it: its slot, any number its caller keeps for it, its
/// place, team and range, how far it detects when its tags detect and the tag of the hidden it
/// detects alone, how far every other group sees round it when its type shows it, and the teams
/// that spy on it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Seer {
    pub(crate) slot: usize,
    pub(crate) position: Vec3,
    pub(crate) team: Team,
    pub(crate) range: Num,
    pub(crate) detect: Option<SeerDetection>,
    pub(crate) shown: Option<Num>,
    pub(crate) spied: TeamSet,
}

/// How far a seer detects, and the tag of the hidden units it detects alone, none for every one.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SeerDetection {
    pub(crate) range: Num,
    pub(crate) of: Option<Tag>,
}

/// What a look counts on: its group's sight, its group's detection, the sight of each of the
/// `groups` but its own, as a shown unit's, or the sight of each group of its key's `spies`, as a
/// spied unit's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    Sight,
    Detection,
    Shown { groups: usize },
    Spied,
}

/// What a seer's sight or its look for the other groups counts: from where, how far, for which
/// group, and the brush it stands in; each cache's key holds only what its look reads, as a
/// cache keeps a key for each unit's slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SightKey {
    position: Vec3,
    range: Num,
    group: usize,
    brush: Option<NonZeroU32>,
}

/// What a seer's detection counts: its look, and the tag of the hidden it detects alone, none
/// for every one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DetectKey {
    sight: SightKey,
    of: Option<Tag>,
}

/// What a spied seer's look counts: its sight, and the groups that spy on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SpiedKey {
    sight: SightKey,
    spies: GroupSet,
}

/// A key of a look's cache.
trait LookKey: Copy + Eq {
    /// Its look's place and reach, and its group and brush.
    fn sight(&self) -> SightKey;

    /// Whom its look counts for.
    fn lookers(&self) -> Lookers;
}

/// Whom a look counts for, as its key says: its group, the brush it stands in, the tag of the
/// hidden a detection detects alone, and the groups that spy on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Lookers {
    group: usize,
    brush: Option<NonZeroU32>,
    of: Option<Tag>,
    spies: GroupSet,
}

impl LookKey for SightKey {
    fn sight(&self) -> SightKey {
        *self
    }

    fn lookers(&self) -> Lookers {
        Lookers {
            group: self.group,
            brush: self.brush,
            of: None,
            spies: GroupSet::NONE,
        }
    }
}

impl LookKey for DetectKey {
    fn sight(&self) -> SightKey {
        self.sight
    }

    fn lookers(&self) -> Lookers {
        Lookers {
            of: self.of,
            ..self.sight.lookers()
        }
    }
}

impl LookKey for SpiedKey {
    fn sight(&self) -> SightKey {
        self.sight
    }

    fn lookers(&self) -> Lookers {
        Lookers {
            spies: self.spies,
            ..self.sight.lookers()
        }
    }
}

/// A box's key among the covers: where it stands, and its shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Covering {
    position: Vec3,
    body: BodyBox,
}

/// A run a reveal counted, and for whom.
#[derive(Debug)]
struct Revealed {
    to: RevealedTo,
    cells: Range<usize>,
}

/// Whom a reveal shows its cells: its team's group, or, for one a script holds, its team alone
/// (04-capabilities/vision.md, A reveal may hold).
#[derive(Debug, Clone, Copy)]
enum RevealedTo {
    Group(usize),
    Team(Team),
}

impl RevealedTo {
    fn count(self, maps: &mut SightMaps, cells: Range<usize>, change: RunChange) {
        match self {
            Self::Group(group) => maps.look(Looker::reveal(group), cells, change),
            Self::Team(team) => maps.look_alone(team, cells, change),
        }
    }
}

/// Built again from the match's units, its reveals and its map: a Vision stage fills it, and a
/// fog that holds no stage's sight, as a restored match's, is filled as a tick starts.
impl Cache for Fog {
    fn installed(_: &World) -> Option<Self> {
        Some(Self::default())
    }

    fn clear(&mut self) {
        *self = Self::default();
    }
}

impl Fog {
    /// Whether it holds a Vision stage's sight.
    pub(crate) const fn is_filled(&self) -> bool {
        self.filled
    }

    /// Whether `team` saw the cell of `position` in the last Vision stage, as a
    /// placement asks of its point (04-capabilities/production.md, A build point its team sees).
    pub fn sees_point(&self, grid: &VisionGrid, position: Vec3, team: Team) -> bool {
        let Some(cell) = grid.grid.cell_of(position).filter(|_| self.filled) else {
            return false;
        };
        self.sees(team, cell..cell + 1, None)
    }

    /// Whether `team` sees a cell of `cells`, a run, by its group's sight or by the cells shown to it
    /// alone, as `SightMaps::sees` tells of a unit its tags hide, `hidden`.
    fn sees(&self, team: Team, cells: Range<usize>, hidden: Option<TagSet>) -> bool {
        let group = self.groups.of(team);
        self.maps.sees(group, cells.clone(), hidden)
            || self.maps.sees_alone((team, group), cells, hidden)
    }

    /// The words of the cells `team` saw in the last Vision stage: its group's, joined in `both`, a
    /// buffer the caller keeps, with those shown to it alone.
    pub(crate) fn seen_words<'a>(&'a self, team: Team, both: &'a mut Vec<u64>) -> &'a [u64] {
        let group = self.maps.revealed(self.groups.of(team));
        let Some(alone) = self.maps.alone(team) else {
            return group;
        };
        both.clear();
        both.extend(group.iter().zip(alone).map(|(group, alone)| group | alone));
        both
    }

    /// The cells of the play area.
    pub(crate) const fn area(&self) -> &CellSpan {
        &self.area
    }

    /// Builds the groups of `grid`'s teams again from `relations`, and empty maps for them, of the
    /// cells of `area`, the play area.
    pub fn rebuild(&mut self, grid: &VisionGrid, relations: &Relations, area: Bounds) {
        self.groups.rebuild(grid.teams, relations);
        self.area = grid.grid.span_of(area);
        self.maps.reset(grid.grid.cells(), self.groups.count());
        self.looks.clear();
        self.detections.clear();
        self.shows.clear();
        self.spied.clear();
        self.revealed.clear();
        self.reveal_ends.clear();
        self.covers.clear();
    }

    /// Counts what `seers` see in place of what the last stage's seers and reveals saw: each
    /// reveals the cells within its range to its group and to the groups of the teams that spy on
    /// it, and those within its detection range to its group's detection when it detects, but the
    /// cells of every brush other than the one it stands in. A seer that looks as it did costs a
    /// compare and a copy of its runs, and one the stage does not see takes its sight back.
    pub(crate) fn see(&mut self, grid: &VisionGrid, seers: impl IntoIterator<Item = Seer>) {
        self.begin_stage();
        for seer in seers {
            self.sight(grid, seer);
        }
        self.end_stage(grid);
    }

    fn begin_stage(&mut self) {
        self.filled = true;
        self.looks.begin_tick();
        self.detections.begin_tick();
        self.shows.begin_tick();
        self.spied.begin_tick();
        self.covers.begin_tick();
    }

    /// Counts `seer`'s sight, its look for the groups that spy on it, and its detection when it
    /// detects, each against the one its slot held.
    fn sight(&mut self, grid: &VisionGrid, seer: Seer) {
        let stands = grid
            .grid
            .cell_of(seer.position)
            .expect("every unit stands within the bounds, which the grid covers");
        let key = SightKey {
            position: grid.look_from(seer.position),
            range: seer.range,
            group: self.groups.of(seer.team),
            brush: grid.brush.brush_of(stands),
        };
        let mut looks = Looks {
            grid,
            area: &self.area,
            maps: &mut self.maps,
            widths: &mut self.widths,
        };
        looks.look(&mut self.looks, seer.slot, key, Look::Sight);
        if let Some(range) = seer.shown {
            let groups = self.groups.count();
            let key = SightKey { range, ..key };
            looks.look(&mut self.shows, seer.slot, key, Look::Shown { groups });
        }
        // A spy sees what its spied unit sees, as the unit's own group does, and detects nothing
        // by it (04-capabilities/vision.md, A type may spy).
        let spies = self.groups.of_teams(seer.spied).without(key.group);
        if spies != GroupSet::NONE {
            let key = SpiedKey { sight: key, spies };
            looks.look(&mut self.spied, seer.slot, key, Look::Spied);
        }
        if let Some(SeerDetection { range, of }) = seer.detect {
            // A detection reveals by its range alone, however the grid's sight looks.
            let key = DetectKey {
                sight: SightKey {
                    position: seer.position,
                    range,
                    ..key
                },
                of,
            };
            looks.look(&mut self.detections, seer.slot, key, Look::Detection);
        }
    }

    /// Takes back the sight and the detection of each seer the stage did not see, as one that
    /// died, lost its sight or stopped detecting.
    fn end_stage(&mut self, grid: &VisionGrid) {
        let groups = self.groups.count();
        let maps = &mut self.maps;
        Self::end_cache(&mut self.looks, grid, Look::Sight, maps);
        Self::end_cache(&mut self.detections, grid, Look::Detection, maps);
        Self::end_cache(&mut self.shows, grid, Look::Shown { groups }, maps);
        Self::end_cache(&mut self.spied, grid, Look::Spied, maps);
    }

    /// Takes back the runs of each look of `cache`, as `look`, that the stage did not see.
    fn end_cache<K: LookKey>(
        cache: &mut RunCache<K>,
        grid: &VisionGrid,
        look: Look,
        maps: &mut SightMaps,
    ) {
        cache.end_tick(|key, runs| {
            key.lookers().each(grid, look, |looker| {
                maps.look_runs(looker, runs, RunChange::Lost);
            });
        });
    }

    /// Takes back the runs of each counted reveal of `reveals` that ended by `now`, which then
    /// leaves `reveals`, and keeps the others' as they are: a reveal never moves, so it counts once
    /// as it comes and once as it goes (04-capabilities/vision.md, A stage that costs what changed).
    pub(crate) fn expire(&mut self, reveals: &mut Reveals, now: Tick) {
        let counted = self.reveal_ends.len();
        let (mut start, mut kept, mut kept_runs) = (0, 0, 0);
        for at in 0..counted {
            let end = self.reveal_ends[at];
            if reveals.get(at).has_ended(now) {
                for Revealed { to, cells } in &self.revealed[start..end] {
                    to.count(&mut self.maps, cells.clone(), RunChange::Lost);
                }
            } else {
                for run in start..end {
                    self.revealed.swap(kept_runs, run);
                    kept_runs += 1;
                }
                self.reveal_ends[kept] = kept_runs;
                kept += 1;
            }
            start = end;
        }
        self.revealed.truncate(kept_runs);
        self.reveal_ends.truncate(kept);
        reveals.drop_ended(now);
    }

    /// Counts each reveal of `reveals` made since the last count: the cells its radius reveals as
    /// the grid's sight looks, brush included.
    pub(crate) fn count_new(&mut self, grid: &VisionGrid, reveals: &Reveals) {
        for reveal in reveals.since(self.reveal_ends.len()) {
            let to = if reveal.shows_team_alone() {
                RevealedTo::Team(reveal.team)
            } else {
                RevealedTo::Group(self.groups.of(reveal.team))
            };
            let (maps, revealed) = (&mut self.maps, &mut self.revealed);
            reveal
                .area
                .runs(grid, &self.area, &mut self.widths, |cells| {
                    to.count(maps, cells.clone(), RunChange::Gained);
                    revealed.push(Revealed { to, cells });
                });
            self.reveal_ends.push(self.revealed.len());
        }
    }

    /// The teams that see `unit`, and its cell: its own group's, and those of each group whose
    /// cells hold it, or, for a unit its tags hide, whose sight and a detection of it by its tags
    /// both hold a cell of it; and, of a disguised unit, the teams of the groups whose sight and
    /// detection both hold one; and each team by the cells shown to it alone, likewise. A unit with a box stands in each cell the box covers, which the
    /// covers keep for its slot while it stands where it stood.
    pub(crate) fn seen_by(&mut self, grid: &VisionGrid, unit: Looked) -> SeenAt {
        let Looked {
            slot,
            position,
            body,
            team,
            hidden,
            disguised,
        } = unit;
        let mut teams = self.groups.members(self.groups.of(team));
        let mut detected = TeamSet::NONE;
        let cell = grid
            .grid
            .cell_of(position)
            .expect("every unit stands within the bounds, which the grid covers");
        let stands = cell..cell + 1;
        let runs = match body {
            Some(body) => {
                let covering = Covering { position, body };
                let runs = self.covers.runs(slot, covering, |run| {
                    grid.grid.box_covers(position, &body, run);
                });
                runs.now
            }
            None => slice::from_ref(&stands),
        };
        for group in 0..self.groups.count() {
            let sees = |hidden| {
                let mut runs = runs.iter();
                runs.any(|run| self.maps.sees(group, run.clone(), hidden))
            };
            if sees(hidden) {
                teams = teams.union(self.groups.members(group));
            }
            if disguised.is_some_and(|tags| sees(Some(tags))) {
                detected = detected.union(self.groups.members(group));
            }
        }
        for &team in self.maps.alone_teams() {
            let of = (team, self.groups.of(team));
            let sees = |hidden| {
                let mut runs = runs.iter();
                runs.any(|run| self.maps.sees_alone(of, run.clone(), hidden))
            };
            if sees(hidden) {
                teams = teams.with(team);
            }
            if disguised.is_some_and(|tags| sees(Some(tags))) {
                detected = detected.with(team);
            }
        }
        SeenAt {
            teams,
            cell,
            detected,
        }
    }
}

/// A unit whose seers the fog finds: its slot among the covers, where it stands, its box, its
/// team, and its tags while they hide it, and while it holds a disguise, which a detection ends.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Looked {
    pub(crate) slot: usize,
    pub(crate) position: Vec3,
    pub(crate) body: Option<BodyBox>,
    pub(crate) team: Team,
    pub(crate) hidden: Option<TagSet>,
    pub(crate) disguised: Option<TagSet>,
}

/// The teams that see a unit, the cell of the grid it stands in, and the teams that detect it, of
/// a disguised unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SeenAt {
    pub(crate) teams: TeamSet,
    pub(crate) cell: usize,
    pub(crate) detected: TeamSet,
}

/// What a look counts on: the grid, the cells of the play area, the maps, and the buffer of a
/// disc's half widths.
#[derive(Debug)]
struct Looks<'a> {
    grid: &'a VisionGrid,
    area: &'a CellSpan,
    maps: &'a mut SightMaps,
    widths: &'a mut Vec<u32>,
}

impl Looks<'_> {
    /// Counts the look of `slot`, `key`, as `look`, against the one `cache` held for it: a sight
    /// and a shown unit's look as the grid looks, a detection by its range.
    fn look<K: LookKey>(&mut self, cache: &mut RunCache<K>, slot: usize, key: K, look: Look) {
        let grid = self.grid;
        let area = self.area;
        let widths = &mut *self.widths;
        let SightKey {
            position, range, ..
        } = key.sight();
        let runs = cache.runs(slot, key, |take| {
            let run = |cells| area.clip(cells).into_iter().for_each(&mut *take);
            match look {
                Look::Sight | Look::Shown { .. } | Look::Spied => {
                    grid.sight_runs(position, range, widths, run);
                }
                Look::Detection => grid.grid.spans_within(position, range, run),
            }
        });
        let before = match runs.key_before {
            Some(before) if before == key => return,
            before => before.map(|before| before.lookers()),
        };
        self.count(look, before, key.lookers(), [runs.before, runs.now]);
    }

    /// Counts a look as `look` whose lookers were `before`, none for a look the slot did not hold,
    /// and are `now`, from its runs before to its runs now: the runs that changed alone where its
    /// lookers stay.
    fn count(
        &mut self,
        look: Look,
        before: Option<Lookers>,
        now: Lookers,
        [runs_before, runs_now]: [&[Range<usize>]; 2],
    ) {
        let (grid, maps) = (self.grid, &mut *self.maps);
        match before {
            Some(before) if before == now => {
                grid.grid
                    .changed_runs(runs_before, runs_now, |cells, change| {
                        now.each(grid, look, |looker| {
                            maps.look(looker, cells.clone(), change);
                        });
                    });
            }
            Some(before) => {
                before.each(grid, look, |looker| {
                    maps.look_runs(looker, runs_before, RunChange::Lost);
                });
                now.each(grid, look, |looker| {
                    maps.look_runs(looker, runs_now, RunChange::Gained);
                });
            }
            None => now.each(grid, look, |looker| {
                maps.look_runs(looker, runs_now, RunChange::Gained);
            }),
        }
    }
}

impl Lookers {
    /// Calls `count` with each looker it counts for as `look`, on `grid`: its group's sight or
    /// detection, the sight of each other group, or of each group that spies on it, but on the
    /// cells its brush hides.
    fn each<'a>(self, grid: &'a VisionGrid, look: Look, mut count: impl FnMut(Looker<'a>)) {
        let hidden = grid.brush.hidden_in(self.brush);
        let of = |group, map| Looker { group, map, hidden };
        match look {
            Look::Sight => count(of(self.group, SightMap::Sight)),
            Look::Detection => count(of(self.group, SightMap::Detection { of: self.of })),
            Look::Shown { groups } => {
                for group in (0..groups).filter(|&group| group != self.group) {
                    count(of(group, SightMap::Sight));
                }
            }
            Look::Spied => {
                for group in self.spies.iter() {
                    count(of(group, SightMap::Sight));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
