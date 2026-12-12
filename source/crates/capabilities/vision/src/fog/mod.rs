use std::num::NonZeroU32;
use std::ops::Range;

use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_declarations::Cache;
use campfire_geometry::{BodyBox, RunChange};
use campfire_math::{Num, Vec3};
use campfire_values::{Relations, Team, TeamSet};

use crate::reveals::Reveals;
use crate::run_cache::RunCache;
use crate::sight_maps::{Looker, SightMap, SightMaps};
use crate::vision_grid::VisionGrid;
use crate::vision_groups::VisionGroups;

/// The grid fog, kept between ticks: the vision groups, the maps of the cells each sees, each
/// seer's look as the last stage counted it, and the cells each box covers. `vision::see` drives
/// it over the match's units, a bench over a scene.
#[derive(Resource, Debug, Default)]
pub struct Fog {
    /// Whether it holds a Vision stage's sight, which a placement reads; a new or a restored
    /// match's fog holds none until it is filled.
    filled: bool,
    groups: VisionGroups,
    maps: SightMaps,
    /// Each seer's look and its runs, by its slot, as the last stage counted them.
    looks: RunCache<LookKey>,
    /// Each detecting seer's detection and its runs, by its slot, as the last stage counted them.
    detections: RunCache<LookKey>,
    /// The runs each counted reveal counted, reveal after reveal, kept until it ends.
    revealed: Vec<Revealed>,
    /// Where each counted reveal's runs end among `revealed`, in the reveals' order: the first
    /// of them, as the reveals are counted in the order made.
    reveal_ends: Vec<usize>,
    /// The cells each box covers, which only its place and shape decide.
    covers: RunCache<Covering>,
}

/// One unit's sight, as a stage takes it: its slot, any number its caller keeps for it, its
/// place, team and range, and how far it detects when its tags detect.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Seer {
    pub(crate) slot: usize,
    pub(crate) position: Vec3,
    pub(crate) team: Team,
    pub(crate) range: Num,
    pub(crate) detect: Option<Num>,
}

/// What a seer's sight or detection counts: from where, how far, for which group, and the brush
/// it stands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LookKey {
    position: Vec3,
    range: Num,
    group: usize,
    brush: Option<NonZeroU32>,
}

/// A box's key among the covers: where it stands, and its shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Covering {
    position: Vec3,
    body: BodyBox,
}

/// A run a reveal counted for its group.
#[derive(Debug)]
struct Revealed {
    group: usize,
    cells: Range<usize>,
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

    /// Whether `team`'s vision group saw the cell of `position` in the last Vision stage, as a
    /// placement asks of its point (04-capabilities/production.md, A build point its team sees).
    pub fn sees_point(&self, grid: &VisionGrid, position: Vec3, team: Team) -> bool {
        let Some(cell) = grid.grid.cell_of(position).filter(|_| self.filled) else {
            return false;
        };
        self.maps.sees(self.groups.of(team), cell..cell + 1, false)
    }

    /// The words of the cells `team`'s vision group saw in the last Vision stage.
    pub(crate) fn seen_words(&self, team: Team) -> &[u64] {
        self.maps.revealed(self.groups.of(team))
    }

    /// Builds the groups of `grid`'s teams again from `relations`, and empty maps for them.
    pub fn rebuild(&mut self, grid: &VisionGrid, relations: &Relations) {
        self.groups.rebuild(grid.teams, relations);
        self.maps.reset(grid.grid.cells(), self.groups.count());
        self.looks.clear();
        self.detections.clear();
        self.revealed.clear();
        self.reveal_ends.clear();
        self.covers.clear();
    }

    /// Counts what `seers` see in place of what the last stage's seers and reveals saw: each
    /// reveals the cells within its range to its group, and those within its detection range to
    /// its group's detection when it detects, but the cells of every brush other than the one it
    /// stands in. A seer that looks as it did costs a compare and a copy of its runs, and one the
    /// stage does not see takes its sight back.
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
        self.covers.begin_tick();
    }

    /// Counts `seer`'s sight, and its detection when it detects, each against the one its slot
    /// held.
    fn sight(&mut self, grid: &VisionGrid, seer: Seer) {
        let stands = grid
            .grid
            .cell_of(seer.position)
            .expect("every unit stands within the bounds, which the grid covers");
        let key = LookKey {
            position: seer.position,
            range: seer.range,
            group: self.groups.of(seer.team),
            brush: grid.brush.brush_of(stands),
        };
        Self::look(
            grid,
            &mut self.looks,
            &mut self.maps,
            seer.slot,
            key,
            SightMap::Sight,
        );
        if let Some(range) = seer.detect {
            let key = LookKey { range, ..key };
            let (detections, maps) = (&mut self.detections, &mut self.maps);
            Self::look(grid, detections, maps, seer.slot, key, SightMap::Detection);
        }
    }

    /// Counts the look of `slot`, `key`, on `map`, against the one `cache` held for it.
    fn look(
        grid: &VisionGrid,
        cache: &mut RunCache<LookKey>,
        maps: &mut SightMaps,
        slot: usize,
        key: LookKey,
        map: SightMap,
    ) {
        let runs = cache.runs(slot, key, |run| {
            grid.grid.spans_within(key.position, key.range, run);
        });
        match runs.key_before {
            Some(before) if before == key => {}
            Some(before) if (before.group, before.brush) == (key.group, key.brush) => {
                let looker = key.looker(grid, map);
                grid.grid
                    .changed_runs(runs.before, runs.now, |cells, change| {
                        maps.look(looker, cells, change);
                    });
            }
            Some(before) => {
                maps.look_runs(before.looker(grid, map), runs.before, RunChange::Lost);
                maps.look_runs(key.looker(grid, map), runs.now, RunChange::Gained);
            }
            None => maps.look_runs(key.looker(grid, map), runs.now, RunChange::Gained),
        }
    }

    /// Takes back the sight and the detection of each seer the stage did not see, as one that
    /// died, lost its sight or stopped detecting.
    fn end_stage(&mut self, grid: &VisionGrid) {
        let maps = &mut self.maps;
        self.looks.end_tick(|key, runs| {
            maps.look_runs(key.looker(grid, SightMap::Sight), runs, RunChange::Lost);
        });
        self.detections.end_tick(|key, runs| {
            maps.look_runs(key.looker(grid, SightMap::Detection), runs, RunChange::Lost);
        });
    }

    /// Takes back the runs of each counted reveal of `reveals` whose last tick came before
    /// `now`, which then leaves `reveals`, and keeps the others' as they are: a reveal never moves,
    /// so it counts once as it comes and once as it goes (04-capabilities/vision.md, A stage that
    /// costs what changed).
    pub(crate) fn expire(&mut self, reveals: &mut Reveals, now: Tick) {
        let counted = self.reveal_ends.len();
        let (mut start, mut kept, mut kept_runs) = (0, 0, 0);
        for at in 0..counted {
            let end = self.reveal_ends[at];
            if reveals.get(at).last < now {
                for Revealed { group, cells } in &self.revealed[start..end] {
                    self.maps
                        .look(Looker::reveal(*group), cells.clone(), RunChange::Lost);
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
        reveals.end_before(now);
    }

    /// Counts each reveal of `reveals` made since the last count: the cells within its radius,
    /// brush included, to its team's group.
    pub(crate) fn count_new(&mut self, grid: &VisionGrid, reveals: &Reveals) {
        for reveal in reveals.since(self.reveal_ends.len()) {
            let group = self.groups.of(reveal.team);
            let looker = Looker::reveal(group);
            let (maps, revealed) = (&mut self.maps, &mut self.revealed);
            grid.grid
                .spans_within(reveal.position, reveal.radius, |cells| {
                    maps.look(looker, cells.clone(), RunChange::Gained);
                    revealed.push(Revealed { group, cells });
                });
            self.reveal_ends.push(self.revealed.len());
        }
    }

    /// The teams that see a unit of `team` at `position`, and its cell: its own group's, and
    /// those of each group whose cells hold it, or, for a unit its tags hide, `hidden`, whose
    /// sight and detection both hold a cell of it. A unit with a box, `body`, stands in each cell the box covers, which the
    /// covers keep for `slot` while it stands where it stood.
    pub(crate) fn seen_by(
        &mut self,
        grid: &VisionGrid,
        slot: usize,
        position: Vec3,
        body: Option<BodyBox>,
        team: Team,
        hidden: bool,
    ) -> SeenAt {
        let mut teams = self.groups.members(self.groups.of(team));
        let cell = grid
            .grid
            .cell_of(position)
            .expect("every unit stands within the bounds, which the grid covers");
        let runs: &[Range<usize>] = match body {
            Some(body) => {
                let covering = Covering { position, body };
                let runs = self.covers.runs(slot, covering, |run| {
                    grid.grid.box_covers(position, &body, run);
                });
                runs.now
            }
            None => &[],
        };
        for group in 0..self.groups.count() {
            let sees = match body {
                Some(_) => runs
                    .iter()
                    .any(|run| self.maps.sees(group, run.clone(), hidden)),
                None => self.maps.sees(group, cell..cell + 1, hidden),
            };
            if sees {
                teams = teams.union(self.groups.members(group));
            }
        }
        SeenAt { teams, cell }
    }
}

/// The teams that see a unit, and the cell of the grid it stands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SeenAt {
    pub(crate) teams: TeamSet,
    pub(crate) cell: usize,
}

impl LookKey {
    /// Whose sight or detection, `map`, it counts, on `grid`.
    fn looker(self, grid: &VisionGrid, map: SightMap) -> Looker<'_> {
        Looker {
            group: self.group,
            map,
            hidden: grid.brush.hidden_in(self.brush),
        }
    }
}

#[cfg(test)]
mod tests;
