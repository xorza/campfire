use std::ops::Range;
use std::sync::Arc;

use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_declarations::Cache;
use campfire_geometry::Grid;
use campfire_math::{Distance, Num, Vec3};
use campfire_sim::StableId;
use campfire_units::{Body, Layer};

use crate::body_index::{BodyIndex, IndexedBody};
use crate::body_layers::BodyLayers;
use crate::corridor::Corridor;
use crate::crowd_costs::CrowdPrice;
use crate::deck_book::DeckLayer;
use crate::deck_joins::{DeckJoins, LayerSide};
use crate::kind_room::KindRoom;
use crate::regions::{Reachable, Regions};
use crate::segment::Segment;
use crate::terrain::WallGrid;
use crate::unit_deck::{DeckChange, UnitDeck};
use crate::walker::Walker;
use crate::walker_kinds::WalkerKinds;
use crate::walled_cells::WalledCells;

/// The map's pathing grid: its bounds in square cells, and for each kind of walker the mode has,
/// its clearance: the points of its room's lattice it cannot stand at, those the walls of its
/// layer block and those a static body it meets blocks, of a living unit that cannot walk, as
/// its room draws them (04-capabilities/navigation.md, A walker's room may be whole cells).
/// Derived from the map and the static bodies, not state: a change of the bodies marks again only
/// the cells of the bodies it touched.
#[derive(Resource, Debug)]
pub(crate) struct PathingGrid {
    grid: Grid,
    /// The kinds of walker: one clearance each, drawn as its room says.
    walkers: WalkerKinds,
    rooms: Arc<[KindRoom]>,
    /// Words of blocked cells a clearance.
    words: usize,
    /// Each clearance's blocked cells, one bit a cell, clearance after clearance.
    blocked: Vec<u64>,
    /// The cells of each clearance the walls block, which no body opens, in the same order, shared
    /// with the searches for room that read them; the same cells column by column, so a segment's
    /// run of rows in a column is one or two words; and whether the walls block any.
    walled: Arc<[u64]>,
    walled_columns: Vec<u64>,
    walls: Vec<bool>,
    /// Each clearance's regions.
    regions: Vec<Regions>,
    /// The runs of cells a body taken away blocked, row by row, and the chunks an update touched,
    /// kept between updates.
    cleared: Vec<Range<usize>>,
    dirty: Vec<bool>,
    /// Each kind of the decks' base with its twin on the deck layer, their regions joined; and
    /// the kinds an update labels again, empty between updates, kept for its buffer.
    joins: DeckJoins,
    rebuilt: Vec<usize>,
}

impl PathingGrid {
    /// The grid over `grid`'s cells for `walkers` and, for each that walks the decks, the walker
    /// of the deck layer of its radius, with the cells `terrain`'s walls block, every cell of the
    /// deck layer but those its decks open, and no static body yet.
    pub(crate) fn new(grid: Grid, walkers: WalkerKinds, terrain: &WallGrid) -> Self {
        let decks = terrain.decks();
        let on_decks = walkers
            .iter()
            .filter_map(|&walker| decks.deck_walker(walker));
        let walkers = walkers.joined(on_decks);
        let rooms: Arc<[KindRoom]> = walkers
            .iter()
            .map(|&walker| walkers.room(grid, walker))
            .collect();
        let words = grid.cells().div_ceil(64);
        let mut walled = vec![0; words * walkers.len()];
        let mut walls = vec![false; walkers.len()];
        let deck_layer = decks.layer.as_ref();
        for (at, (walker, room)) in walkers.iter().zip(rooms.iter()).enumerate() {
            let cells = &mut walled[at * words..(at + 1) * words];
            if let Some(deck_layer) = deck_layer.filter(|deck| deck.layer == walker.layer) {
                cells.fill(!0);
                if let Some(last) = cells.last_mut()
                    && !grid.cells().is_multiple_of(64)
                {
                    *last = (1 << (grid.cells() % 64)) - 1;
                }
                deck_layer.corridor_cells(room.lattice(), room.reach(), |cell| {
                    cells[cell / 64] &= !(1 << (cell % 64));
                });
            } else {
                room.walls(terrain.blocked(&grid, *walker).as_deref(), cells);
            }
            walls[at] = cells.iter().any(|&word| word != 0);
        }
        let mut walled_columns = vec![0; walled.len()];
        for at in 0..walkers.len() {
            let span = at * words..(at + 1) * words;
            Self::by_column(&grid, &walled[span.clone()], &mut walled_columns[span]);
        }
        let blocked = walled.clone();
        let walled = Arc::from(walled);
        let regions = Self::regions_of(&grid, &blocked, words, walkers.len());
        let chunks = regions.first().map_or(0, Regions::chunks);
        let mut joins = DeckJoins::new(&rooms, &walkers, decks.layer.as_ref());
        joins.join_all(&regions, &blocked, words);
        Self {
            grid,
            blocked,
            walled,
            walled_columns,
            walls,
            walkers,
            rooms,
            words,
            regions,
            cleared: Vec::new(),
            dirty: vec![false; chunks],
            joins,
            rebuilt: Vec::new(),
        }
    }

    /// The regions of each of `walkers` clearances of `blocked`, `words` words a clearance.
    fn regions_of(grid: &Grid, blocked: &[u64], words: usize, walkers: usize) -> Vec<Regions> {
        (0..walkers)
            .map(|at| Regions::new(grid, &blocked[at * words..(at + 1) * words]))
            .collect()
    }

    /// Follows the last update of `statics`, which held the static bodies this grid was marked
    /// from: in each clearance, the cells of each body its kind meets that the update took away
    /// open, then the bodies still near mark them again, and each body it put in marks its own;
    /// each clearance's regions are labeled again in the chunks those cells lie in.
    pub(crate) fn update(&mut self, statics: &BodyIndex) {
        let Self {
            walkers,
            rooms,
            words: count,
            blocked,
            walled,
            regions,
            cleared,
            dirty,
            joins,
            rebuilt,
            ..
        } = self;
        for (at, (&walker, room)) in walkers.iter().zip(rooms.iter()).enumerate() {
            let span = at * *count..(at + 1) * *count;
            let (words, walled) = (&mut blocked[span.clone()], &walled[span]);
            let regions = &mut regions[at];
            dirty.fill(false);
            let ours = |body: &&IndexedBody| body.meets(walker);
            for body in statics.removed().iter().filter(ours) {
                cleared.clear();
                room.body_runs(body.placed(), |cells| {
                    regions.touch(cells.clone(), dirty);
                    for cell in cells.clone() {
                        let bit = 1 << (cell % 64);
                        words[cell / 64] = words[cell / 64] & !bit | walled[cell / 64] & bit;
                    }
                    cleared.push(cells);
                });
                // A point another body blocks too lies within the room's margin of each, so the
                // other's bounding box comes within this one's bound and twice the margin.
                let reach = body.shape.bound() + room.margin() + room.margin();
                statics.near(walker, body.position, reach, |other| {
                    room.body_runs(other.placed(), |cells| {
                        let at = cleared.partition_point(|run| run.end <= cells.start);
                        let Some(run) = cleared.get(at) else {
                            return;
                        };
                        for cell in cells.start.max(run.start)..cells.end.min(run.end) {
                            words[cell / 64] |= 1 << (cell % 64);
                        }
                    });
                });
            }
            for body in statics.added().iter().filter(ours) {
                room.body_runs(body.placed(), |cells| {
                    regions.touch(cells.clone(), dirty);
                    for cell in cells {
                        words[cell / 64] |= 1 << (cell % 64);
                    }
                });
            }
            if dirty.contains(&true) {
                regions.rebuild(words, dirty);
                rebuilt.push(at);
            }
        }
        for &at in rebuilt.iter() {
            joins.join(at, regions, blocked, *count);
        }
        rebuilt.clear();
    }

    /// Takes `units` for the decks of the living units, sorted by id: on each kind of the deck
    /// layer, the corridors of the decks that went close, and those of every living deck open
    /// where they closed or a new one lies, each clearance's regions labeled again in the chunks
    /// those cells lie in; then the entries are marked and the sets joined again. No static body
    /// lies on the deck layer, as no type's does, so a corridor's cells are its walls' alone
    /// (04-capabilities/navigation.md, A deck falls with its unit).
    pub(crate) fn set_unit_decks(&mut self, units: &[UnitDeck]) -> DeckChange {
        debug_assert!(units.is_sorted_by_key(|unit| unit.id));
        let Some(decks) = self.joins.decks() else {
            debug_assert!(
                units.is_empty(),
                "a unit's deck in a match of no deck layer"
            );
            return DeckChange::default();
        };
        let deck_layer = decks.layer;
        let held = |unit: &UnitDeck| units.binary_search_by_key(&unit.id, |held| held.id);
        let closed: Vec<UnitDeck> = (self.joins.unit_decks())
            .filter(|unit| held(unit).map_or(true, |at| units[at] != *unit))
            .collect();
        let change = DeckChange {
            opened: units.len() + closed.len() > self.joins.unit_decks().count(),
            closed: !closed.is_empty(),
        };
        if change == DeckChange::default() {
            return change;
        }
        let Self {
            grid,
            walkers,
            rooms,
            words: count,
            blocked,
            walled,
            walled_columns,
            regions,
            dirty,
            ..
        } = self;
        let mut walls = walled.to_vec();
        for (at, (&Walker { layer, .. }, room)) in walkers.iter().zip(rooms.iter()).enumerate() {
            if layer != deck_layer {
                continue;
            }
            let span = at * *count..(at + 1) * *count;
            let (words, walls) = (&mut blocked[span.clone()], &mut walls[span.clone()]);
            let regions = &mut regions[at];
            dirty.fill(false);
            for unit in &closed {
                let corridor = Corridor {
                    deck: &unit.deck,
                    grid: room.lattice(),
                    reach: room.reach(),
                };
                corridor.cells(|cell| {
                    let bit = 1 << (cell % 64);
                    if walls[cell / 64] & bit == 0 {
                        walls[cell / 64] |= bit;
                        words[cell / 64] |= bit;
                        regions.touch(cell..cell + 1, dirty);
                    }
                });
            }
            let living = decks.decks[..self.joins.map_decks()].iter();
            for deck in living.chain(units.iter().map(|unit| &unit.deck)) {
                let corridor = Corridor {
                    deck,
                    grid: room.lattice(),
                    reach: room.reach(),
                };
                corridor.cells(|cell| {
                    let bit = 1 << (cell % 64);
                    if walls[cell / 64] & bit != 0 {
                        walls[cell / 64] &= !bit;
                        words[cell / 64] &= !bit;
                        regions.touch(cell..cell + 1, dirty);
                    }
                });
            }
            if dirty.contains(&true) {
                regions.rebuild(words, dirty);
            }
            let columns = &mut walled_columns[span];
            columns.fill(0);
            Self::by_column(grid, walls, columns);
        }
        *walled = Arc::from(walls);
        self.joins.set_units(&self.rooms, units);
        self.joins
            .join_all(&self.regions, &self.blocked, self.words);
        change
    }

    /// The deck layer, with every living deck, the map's and the units'; none in a match of no
    /// deck layer.
    pub(crate) const fn decks(&self) -> Option<&DeckLayer> {
        self.joins.decks()
    }

    /// Its cells.
    pub(crate) const fn grid(&self) -> &Grid {
        &self.grid
    }

    /// The side of a cell.
    pub(crate) const fn cell(&self) -> Num {
        self.grid.cell()
    }

    /// How many cells it holds.
    pub(crate) const fn cells(&self) -> usize {
        self.grid.cells()
    }

    /// The grid's cells and the cells its walls block each kind of walker from, sharing them.
    pub(crate) fn walled_cells(&self) -> WalledCells {
        let rooms = Arc::clone(&self.rooms);
        WalledCells::new(
            self.grid,
            self.walkers.clone(),
            rooms,
            Arc::clone(&self.walled),
        )
    }

    /// Whether `cells` holds this grid's walled cells, as `walled_cells` gave them.
    pub(crate) fn shares_walls(&self, cells: &WalledCells) -> bool {
        cells.shares(&self.walled)
    }

    /// The cells `walker` may stand in, when it is one of the mode's kinds of walker: for the
    /// walker of a unit that may not walk.
    pub(crate) fn serving(&self, walker: Walker) -> Option<Clearance<'_>> {
        let at = self.walkers.position(walker)?;
        Some(self.clearance_at(at, walker))
    }

    /// How near its point a static body may come to `walker`: its room's reach, or the radius of
    /// one of no kind of the mode's.
    pub(crate) fn reach(&self, walker: Walker) -> Distance {
        self.serving(walker)
            .map_or(walker.radius, |clearance| clearance.reach())
    }

    /// The cells `walker`, a walking unit's, may stand in: every unit that walks is of one of the
    /// mode's kinds of walker, as the load builds them and a restore checks its route.
    pub(crate) fn clearance(&self, walker: Walker) -> Clearance<'_> {
        self.serving(walker)
            .expect("a walking unit's kind of walker")
    }

    /// The layers `body`, a walker's at `at`, meets others on, on `grid`, if its match has one
    /// (04-capabilities/navigation.md, A deck's end is on both layers).
    pub(crate) fn body_layers(grid: Option<&Self>, body: &Body, at: Vec3) -> BodyLayers {
        BodyLayers::new(body.layer(), grid.and_then(|grid| grid.end_layer(body, at)))
    }

    /// The other layer `body`, a walker's at `at`, stands on at a deck's end, as
    /// `DeckLayer::end_layer` says; none elsewhere, or with no decks.
    fn end_layer(&self, body: &Body, at: Vec3) -> Option<Layer> {
        self.decks()?.end_layer(self.grid(), body, [at.x, at.z])
    }

    /// The layer the decks of `layer` lie over, or `layer` of none: one for every two layers on
    /// which two bodies may meet.
    pub(crate) fn base_of(&self, layer: Layer) -> Layer {
        self.decks()
            .filter(|decks| decks.layer == layer)
            .map_or(layer, |decks| decks.over)
    }

    /// The layers a route's search spans: two where the decks give a kind a twin, else one.
    pub(crate) const fn layers_searched(&self) -> usize {
        if self.joins.is_empty() { 1 } else { 2 }
    }

    /// The layer a route of `walker`, a kind of the mode's, to `point` ends on: its twin's for a
    /// point the twin takes, else its own (04-capabilities/navigation.md, A goal over a deck is
    /// on it).
    pub(crate) fn layer_at(&self, walker: Walker, point: Vec3) -> Layer {
        self.twin(walker)
            .filter(|twin| twin.takes(point))
            .map_or(walker.layer, |twin| twin.layer())
    }

    /// The twin of `walker`, a kind of the mode's, across the decks; none for one of a layer no
    /// deck joins.
    pub(crate) fn twin(&self, walker: Walker) -> Option<Twin<'_>> {
        let at = self.walkers.position(walker).expect("a kind of the mode's");
        self.joins.twin_of(at)?;
        Some(Twin { grid: self, at })
    }

    /// The cells the kind at `at` among the mode's may stand in.
    fn kind_clearance(&self, at: usize) -> Clearance<'_> {
        self.clearance_at(at, self.walkers.iter().as_slice()[at])
    }

    /// The cells `walker`, the kind at `at` among the mode's, may stand in.
    fn clearance_at(&self, at: usize, walker: Walker) -> Clearance<'_> {
        let span = at * self.words..(at + 1) * self.words;
        let room = &self.rooms[at];
        Clearance {
            room,
            walker,
            regions: &self.regions[at],
            words: &self.blocked[span.clone()],
            walled: self.walls[at].then(|| &self.walled[span.clone()]),
            walled_columns: self.walls[at].then(|| &self.walled_columns[span]),
        }
    }

    /// Marks in `columns`, which holds none, the cells of `cells`, which number them row by row,
    /// column by column: the cell at `column` and `row` at `column × rows + row`.
    fn by_column(grid: &Grid, cells: &[u64], columns: &mut [u64]) {
        let (width, rows) = (grid.columns(), grid.rows());
        for cell in (0..grid.cells()).filter(|&cell| cells[cell / 64] & (1 << (cell % 64)) != 0) {
            let at = cell % width * rows + cell / width;
            columns[at / 64] |= 1 << (at % 64);
        }
    }
}

/// A walker's twin across the decks, from the walker's side: the grid that holds both, and the
/// walker's kind's place among its kinds.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Twin<'a> {
    grid: &'a PathingGrid,
    at: usize,
}

impl<'a> Twin<'a> {
    /// The twin's clearance.
    pub(crate) fn other(&self) -> Clearance<'a> {
        let other = self.grid.joins.twin_of(self.at).expect("a twin's kind");
        self.grid.kind_clearance(other)
    }

    /// The twin's layer.
    pub(crate) fn layer(&self) -> Layer {
        self.other().walker().layer
    }

    /// Whether a walker steps to its twin at `cell`, where both may stand.
    pub(crate) fn steps(&self, cell: usize) -> bool {
        self.grid.joins.steps(self.at, cell)
    }

    /// Whether `goal` lies on the twin's layer (04-capabilities/navigation.md, A goal over a deck
    /// is on it).
    pub(crate) fn takes(&self, goal: Vec3) -> bool {
        self.grid.joins.takes(self.at, goal)
    }

    /// The groups of the sets of `reach`, of the regions of `side`.
    pub(crate) fn joined(&self, reach: Reachable, side: LayerSide) -> Reachable {
        reach.joined(self.groups(side))
    }

    /// The groups of the sets of the regions of `side`.
    pub(crate) fn groups(&self, side: LayerSide) -> &'a [u32] {
        self.grid.joins.groups(self.at, side)
    }
}

/// The points of the pathing grid one kind of walker may stand at: the lattice of its room, each
/// a cell's center, and the reach every static body keeps from it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Clearance<'a> {
    room: &'a KindRoom,
    walker: Walker,
    regions: &'a Regions,
    words: &'a [u64],
    /// The cells the walls block it from, when they block any, row by row and column by column.
    walled: Option<&'a [u64]>,
    walled_columns: Option<&'a [u64]>,
}

impl Clearance<'_> {
    pub(crate) const fn grid(&self) -> &Grid {
        self.room.lattice()
    }

    pub(crate) const fn walker(&self) -> Walker {
        self.walker
    }

    /// How near its point a static body may come: its room's reach.
    pub(crate) const fn reach(&self) -> Distance {
        self.room.reach()
    }

    /// The walker as the static bodies meet it: on its layer, of its room's reach for a radius
    /// (04-capabilities/navigation.md, A walker's body and its room are apart).
    pub(crate) const fn statics_walker(&self) -> Walker {
        Walker {
            radius: self.room.reach(),
            ..self.walker
        }
    }

    pub(crate) const fn regions(&self) -> &Regions {
        self.regions
    }

    /// Marks in `cells`, which holds none, the cells the static body of `unit`, which comes within
    /// a cell of `near`, alone blocks the walker from, and pushes each run it marked into `runs`:
    /// those of its room's points the body blocks that neither the walls nor another body do, as a
    /// removal of the body would open them (04-capabilities/navigation.md, A walker passes through
    /// the building it walks into).
    pub(crate) fn excuse(
        &self,
        statics: &BodyIndex,
        (unit, near): (StableId, Vec3),
        cells: &mut [u64],
        runs: &mut Vec<Range<usize>>,
    ) {
        let walker = self.walker;
        let mut body = None;
        statics.near(walker, near, self.grid().cell(), |found| {
            if found.id == unit {
                body = Some(*found);
            }
        });
        let Some(body) = body else {
            return;
        };
        let walled = self.walled;
        self.room.body_runs(body.placed(), |run| {
            for cell in run.clone() {
                let bit = 1 << (cell % 64);
                let wall = walled.map_or(0, |walled| walled[cell / 64] & bit);
                cells[cell / 64] |= bit & !wall;
            }
            runs.push(run);
        });
        // Another body that blocks a point this one does lies within the room's margin of it, as
        // a removal finds it.
        let reach = body.shape.bound() + self.room.margin() + self.room.margin();
        statics.near(walker, body.position, reach, |other| {
            if other.id == unit {
                return;
            }
            self.room.body_runs(other.placed(), |run| {
                for cell in run {
                    cells[cell / 64] &= !(1 << (cell % 64));
                }
            });
        });
    }

    /// Whether `segment` touches a cell the walls block the walker from, exactly, corners
    /// included, or one a unit `crowd` prices stands in, in one pass over its cells; each cell it
    /// visits to tell adds to `work`.
    pub(crate) fn is_walled(
        &self,
        segment: Segment,
        crowd: Option<CrowdPrice<'_>>,
        work: &mut u32,
    ) -> bool {
        if self.walled_columns.is_none() && crowd.is_none() {
            return false;
        }
        let (rows, columns) = (self.room.lattice().rows(), self.room.lattice().columns());
        let (from, to) = (segment.start(), segment.end());
        self.room
            .lattice()
            .touches_columns(from, to, |column, run| {
                let cells = column * rows + run.start..column * rows + run.end;
                let walled = self
                    .walled_columns
                    .and_then(|words| Clearance::first_set(words, cells.clone()));
                // A cell the unit the walker walks into alone holds is no unit's to it.
                let stood = crowd.and_then(|crowd| {
                    let mut from = cells.start;
                    loop {
                        let at = Clearance::first_set(crowd.stood(), from..cells.end)?;
                        if crowd.stands((at - column * rows) * columns + column) {
                            return Some(at);
                        }
                        from = at + 1;
                    }
                });
                let hit = walled.into_iter().chain(stood).min();
                let visited = hit.map_or(cells.end, |at| at + 1) - cells.start;
                *work += u32::try_from(visited).expect("a column's rows fit u32");
                hit.is_some()
            })
    }

    /// The first of `cells` set in `words`.
    const fn first_set(words: &[u64], cells: Range<usize>) -> Option<usize> {
        let mut at = cells.start;
        while at < cells.end {
            let shift = at % 64;
            let mut bits = words[at / 64] >> shift;
            let left = cells.end - at;
            if left < 64 - shift {
                bits &= (1 << left) - 1;
            }
            if bits != 0 {
                return Some(at + bits.trailing_zeros() as usize);
            }
            at += 64 - shift;
        }
        None
    }

    /// Whether the step `segment` touches a cell the walls block the walker from, exactly, but the
    /// cell it starts in: a walker collision pushed into a wall's margin may still step out.
    pub(crate) fn walls_block_step(&self, segment: Segment) -> bool {
        self.walled.is_some_and(|walled| {
            let start = self.room.lattice().nearest_cell(segment.start());
            let blocked =
                |cell: usize| cell != start && walled[cell / 64] & (1 << (cell % 64)) != 0;
            self.room
                .lattice()
                .touches(segment.start(), segment.end(), blocked)
        })
    }

    /// Whether the walls block the walker from the cell `point` stands in, or `point` lies outside
    /// the grid, whatever the static bodies block: the terrain a wheel's arc may not cross
    /// (04-capabilities/navigation.md, A wheel's arc is tested on the pathing grid).
    pub(crate) fn walled_at(&self, point: Vec3) -> bool {
        let Some(cell) = self.room.lattice().cell_of(point) else {
            return true;
        };
        self.walled
            .is_some_and(|walled| walled[cell / 64] & (1 << (cell % 64)) != 0)
    }

    /// Whether a walker may stand in `cell`.
    pub(crate) const fn open(&self, cell: usize) -> bool {
        self.words[cell / 64] & (1 << (cell % 64)) == 0
    }
}

/// The map's install builds it, of the map's walkers.
impl Cache for PathingGrid {
    fn installed(_: &World) -> Option<Self> {
        None
    }

    /// As the load built it: no static body, each cell blocked by the walls alone.
    fn clear(&mut self) {
        self.blocked.copy_from_slice(&self.walled);
        self.regions = Self::regions_of(&self.grid, &self.blocked, self.words, self.walkers.len());
        self.joins
            .join_all(&self.regions, &self.blocked, self.words);
        self.cleared.clear();
        self.dirty.fill(false);
    }
}

#[cfg(test)]
mod tests;
