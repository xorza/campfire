use std::ops::Range;

use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_declarations::Cache;
use campfire_geometry::Grid;
use campfire_math::{Distance, Num, Vec3};
use campfire_sim::StableId;

use crate::body_index::{BodyIndex, IndexedBody};
use crate::crowd_costs::{CrowdCosts, CrowdPrice};
use crate::deck_joins::LayerSide;
use crate::pathing_grid::Clearance;
use crate::pathing_grid::Twin;
use crate::planned_legs::PlannedLegs;
use crate::regions::{NearestScratch, Reachable};
use crate::route::RouteFound;
use crate::route_planner::held_area::HeldArea;
use crate::route_planner::open_cells::OpenCells;
use crate::segment::Segment;

#[cfg(feature = "internals")]
pub(crate) mod bench;
pub(crate) mod held_area;
pub(crate) mod open_cells;
mod scans;
mod yield_place;

/// Plans routes by A* on a clearance of the pathing grid: eight neighbors, a straight step costing
/// 10 and a diagonal 14, a long route's step into a cell a unit stands in more by the crowd's
/// price, and no diagonal past a blocked cell, so a route never cuts a blocked corner. The estimate
/// is the octile distance, which never overestimates those costs, so the route is a cheapest one;
/// among equal totals the cell with the lower estimate goes first, then the lower cell number, so
/// every run plans the same route. A goal a walker cannot stand on gives way to the open cell
/// nearest it, and a goal no route reaches to the nearest cell the walker reaches, which the
/// clearance's regions find before the search; a short route, which they do not serve, ends on the
/// reached cell nearest it. The route then keeps only the cells where the straight line from the
/// waypoint before would overlap a body, touch a cell the walls block or a priced one, each tested
/// exactly, so a route that goes round a crowd stays round it. The buffers stay between routes, and
/// a route touches only the cells it reaches. Its work, long routes and short, counts against one
/// limit a tick, as many units as the grid has cells: a cell expanded, a cell scanned for the
/// nearest one, a line tested against the bodies, and a cell a line's test against the walls
/// visits.
#[derive(Resource, Debug)]
pub struct RoutePlanner {
    /// The route each cell was last reached in, as twice its number, plus one once expanded.
    marks: Vec<u64>,
    /// Each reached cell's cost from the start, and the cell it was reached from.
    costs: Vec<u32>,
    came_from: Vec<u32>,
    /// The number of searches run.
    routes: u64,
    open: OpenCells,
    /// The cells of the route, the last first.
    cells: Vec<u32>,
    /// The cells the search expanded, in order, for the nearest to the goal when it fails.
    expanded: Vec<u32>,
    /// A short route's window cells its blockers block, one bit a cell, row by row.
    overlay: Vec<u64>,
    /// A short route's window cells the friends it crosses hold, one bit a cell, row by row.
    crossed: Vec<u64>,
    /// The cells of its layer the unit a walker walks into alone blocks it from, one bit a cell,
    /// row by row, which it may pass, and the runs marked, which the next route clears.
    excused: Vec<u64>,
    excused_runs: Vec<Range<usize>>,
    /// The buffers of the search for the nearest reachable cell to a goal.
    nearest: NearestScratch,
    /// The cells of a layer; a search across the decks numbers the twin's cells after them.
    cells_count: usize,
}

/// What a scan of the planner found, and the work it did, which its caller counts against the
/// tick's `RouteBudget`: unread, it fails the build, so no scan's work is dropped.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Scan<T> {
    pub(crate) found: T,
    pub(crate) work: u32,
}

/// Where a route may go: the clearance of its walker with the static bodies it was marked from;
/// on a short route, its window and blockers, all of the walker's layer; and on a long route, what
/// the units that stand cost it, and the walker's twin across the decks, which it may step to at
/// an entry; the unit the walker walks into, whose static body blocks none of its lines; and the
/// play area a person's walker is held to. A short route has no twin: it stays on its walker's
/// layer.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Walkable<'a> {
    pub(crate) clearance: Clearance<'a>,
    pub(crate) statics: &'a BodyIndex,
    pub(crate) short: Option<Short<'a>>,
    pub(crate) crowd: Option<CrowdPrice<'a>>,
    pub(crate) twin: Option<Twin<'a>>,
    pub(crate) ignores: Option<StableId>,
    pub(crate) area: Option<&'a HeldArea>,
}

/// A short route's window of cells, which it stays in, the units that block it there, and the
/// friends it crosses there at Zero Hour's price of a cell an ally that stands holds, on none of
/// which a step aside ends (04-capabilities/navigation.md, A friend yields across the friends it
/// may not move).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Short<'a> {
    pub(crate) window: Window,
    pub(crate) blockers: &'a [IndexedBody],
    pub(crate) crossed: &'a [IndexedBody],
}

/// A square of cells, columns and rows from `low` to `high`, both in, `[column, row]` each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Window {
    pub(super) low: [usize; 2],
    pub(super) high: [usize; 2],
}

/// The way a walker passes, which a friend that steps aside clears: the walker's place, then the
/// points of its route ahead, and the walker's radius.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Passage<'a> {
    pub(crate) points: &'a [Vec3],
    pub(crate) radius: Distance,
}

/// One search's target, its column and row, none for a search that floods its window, and its
/// marks.
#[derive(Debug, Clone, Copy)]
struct Search {
    to: Option<usize>,
    at: Option<[usize; 2]>,
    seen: u64,
    done: u64,
}

/// What planning a route cost, whether it ends on the goal, and whether it goes through a unit of
/// the walker's team. Its caller counts its work against the tick's `RouteBudget`.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Planned {
    /// The cost of the route's cells, 10 a straight step, which only the tests read.
    #[cfg(test)]
    pub(crate) cost: u32,
    /// The cells the search expanded.
    pub(crate) expanded: u32,
    /// All the work it did, the cells expanded among it.
    pub(crate) work: u32,
    pub(crate) reached: bool,
    /// Whether its cells go through one a unit of the walker's team stands in, of those the
    /// crowd's price charges.
    pub(crate) through: bool,
}

impl Planned {
    /// What it found of its route, as the route keeps it.
    pub(crate) const fn found(self) -> RouteFound {
        RouteFound {
            reached: self.reached,
            through: self.through,
        }
    }
}

impl Window {
    /// The cells up to `half` cells from `cell` along each axis, within `grid`.
    pub(crate) fn around(grid: &Grid, cell: usize, half: usize) -> Self {
        let (column, row) = (cell % grid.columns(), cell / grid.columns());
        Self {
            low: [column.saturating_sub(half), row.saturating_sub(half)],
            high: [
                (column + half).min(grid.columns() - 1),
                (row + half).min(grid.rows() - 1),
            ],
        }
    }

    pub(crate) const fn contains(&self, column: usize, row: usize) -> bool {
        self.low[0] <= column && column <= self.high[0] && self.low[1] <= row && row <= self.high[1]
    }

    const fn cells(&self) -> usize {
        (self.high[0] - self.low[0] + 1) * (self.high[1] - self.low[1] + 1)
    }

    /// The number of a cell of the window, row by row from its first.
    const fn local(&self, column: usize, row: usize) -> usize {
        (row - self.low[1]) * (self.high[0] - self.low[0] + 1) + column - self.low[0]
    }
}

impl<'a> Walkable<'a> {
    /// What a route may cross, for any route: the cells of `clearance`, past the bodies of
    /// `statics`.
    pub(crate) const fn of(clearance: Clearance<'a>, statics: &'a BodyIndex) -> Self {
        Walkable {
            clearance,
            statics,
            short: None,
            crowd: None,
            twin: None,
            ignores: None,
            area: None,
        }
    }

    /// It, for a walker held to `area`, a person's (04-capabilities/navigation.md, A person's
    /// routes stay in the play area).
    pub(crate) const fn held_to(self, area: Option<&'a HeldArea>) -> Self {
        Self { area, ..self }
    }

    /// It, for a walker that walks into `unit`, whose static body it passes through, as Zero
    /// Hour's `ignoreObstacle` lets a dozer through the building it builds
    /// (04-capabilities/navigation.md, A walker passes through the building it walks into).
    pub(crate) const fn ignoring(self, unit: Option<StableId>) -> Self {
        Self {
            ignores: unit,
            ..self
        }
    }

    /// It, with the walker's twin across the decks, which a long route may step to
    /// (04-capabilities/navigation.md, A route crosses at an entry).
    pub(crate) const fn across(self, twin: Option<Twin<'a>>) -> Self {
        Self { twin, ..self }
    }

    /// What a route may cross on `side`: itself, or on its twin's layer, past the same static
    /// bodies, with no price and no twin.
    fn on(self, side: LayerSide) -> Self {
        match side {
            LayerSide::Own => self,
            LayerSide::Twin => {
                let twin = self.twin.expect("a route on the twin's side has a twin");
                (Self::of(twin.other(), self.statics).ignoring(self.ignores)).held_to(self.area)
            }
        }
    }

    /// The reachable sets of `cell` on `side`, joined with the twin's across the entries when
    /// the walker has a twin.
    fn reach(&self, side: LayerSide, cell: usize) -> Reachable {
        let clearance = self.on(side).clearance;
        let reach = clearance.regions().reach(cell);
        self.twin.map_or(reach, |twin| twin.joined(reach, side))
    }

    /// The cell of `side` nearest `goal` in the reachable sets `leaves`, as `reach` gives them.
    fn nearest(
        &self,
        side: LayerSide,
        leaves: Reachable,
        goal: Vec3,
        (scratch, work): (&mut NearestScratch, &mut u32),
    ) -> Option<usize> {
        let clearance = self.on(side).clearance;
        let groups = self.twin.map(|twin| twin.groups(side));
        let grid = clearance.grid();
        clearance
            .regions()
            .nearest(grid, leaves, groups, goal, scratch, work)
    }

    /// It, priced by `crowd`, as a long route is (04-capabilities/navigation.md, A route prices the
    /// units on it).
    pub(crate) const fn priced(self, crowd: Option<CrowdPrice<'a>>) -> Self {
        Self { crowd, ..self }
    }

    /// Whether something blocks a walker along `segment`: a static body, a cell the walls block it
    /// from, a short route's blocker, a cell the crowd prices, or the edge of the area it is held
    /// to, which it may cross into and not out of.
    pub(crate) fn blocks(&self, segment: Segment) -> bool {
        self.blocks_counting(segment, &mut 0)
    }

    /// Whether something blocks a walker along `segment`, as `blocks` says; each row of the
    /// static index its test searches, each body it tests, and each cell the walls' test visits
    /// adds to `work`.
    fn blocks_counting(&self, segment: Segment, work: &mut u32) -> bool {
        let walker = self.clearance.walker();
        let statics =
            (self.statics).blocks_where(segment, self.clearance.statics_walker(), |body| {
                self.ignores != Some(body.id)
            });
        *work = work.saturating_add(statics.work);
        statics.blocked
            || self.area.is_some_and(|area| area.leaves(segment))
            || self.clearance.is_walled(segment, self.crowd, work)
            || self.short.is_some_and(|short| {
                (short.blockers.iter()).any(|body| body.comes_closer(segment, walker.radius))
            })
    }
}

impl Passage<'_> {
    /// Whether `place` lies past the passage's end, along the way from its first point to its
    /// last: a unit that steps there yields ahead of the walker, not to its side
    /// (04-capabilities/navigation.md, A friend yields through the friends that yield).
    pub(crate) fn leads_to(&self, place: Vec3) -> bool {
        let [first, .., end] = self.points else {
            return false;
        };
        end.ground_offset(place).dot(first.ground_offset(*end)) > Num::ZERO
    }

    /// Whether `body` comes no closer to any leg of the passage than the walker's radius, so the
    /// walker passes it.
    pub(crate) fn clears(&self, body: IndexedBody) -> bool {
        (self.points.windows(2))
            .all(|leg| !body.comes_closer(Segment::new(leg[0], leg[1]), self.radius))
    }
}

impl RoutePlanner {
    const STRAIGHT: u32 = 10;
    const DIAGONAL: u32 = 14;

    /// A planner for routes on `grid`'s cells, whose searches span `layers` layers: one, or two,
    /// a walker's and its twin's across the decks.
    pub fn new(grid: &Grid, layers: usize) -> Self {
        assert!((1..=2).contains(&layers), "a search spans one layer or two");
        Self::of_cells(grid.cells(), layers)
    }

    fn of_cells(cells: usize, layers: usize) -> Self {
        let nodes = layers * cells;
        Self {
            marks: vec![0; nodes],
            costs: vec![0; nodes],
            came_from: vec![0; nodes],
            routes: 0,
            open: OpenCells::new(),
            cells: Vec::new(),
            expanded: Vec::new(),
            overlay: Vec::new(),
            crossed: Vec::new(),
            excused: vec![0; cells.div_ceil(64)],
            excused_runs: Vec::new(),
            nearest: NearestScratch::default(),
            cells_count: cells,
        }
    }

    /// The work a tick's routes on its grid may do: a unit a cell.
    pub(crate) fn limit(&self) -> u64 {
        u64::try_from(self.cells_count).expect("a grid has at most 2²² cells")
    }

    /// The node of `cell` on `side`: the cell's number, past the layer's cells on the twin's.
    const fn node(&self, side: LayerSide, cell: usize) -> usize {
        match side {
            LayerSide::Own => cell,
            LayerSide::Twin => self.cells_count + cell,
        }
    }

    /// The side and the cell of `node`.
    const fn of_node(&self, node: usize) -> (LayerSide, usize) {
        if node < self.cells_count {
            (LayerSide::Own, node)
        } else {
            (LayerSide::Twin, node - self.cells_count)
        }
    }

    /// Plans the route from `start` to `goal`, both taken to the nearest point of the bounds, on
    /// `walkable`, into `waypoints` at the goal's height. The route ends on the goal when the
    /// walker may stand there, even in a cell whose center it may not, and a route reaches it.
    /// Otherwise it ends on the center of the open cell nearest the goal, or of the cell nearest it
    /// the walker reaches, ties to the lower number, or on a short route to the cheaper, then to
    /// the lower number; with no open cell, it is empty. A walker that walks into a unit passes
    /// the cells its static body alone blocks on the walker's layer, so a goal in them is
    /// reached through them, or the walker's region floods for it. A start in a blocked cell may
    /// leave it for an open one beside it, and a long route's start with none beside it leaves from
    /// the open cell nearest it. A short route's goal is in its window. With a twin across the
    /// decks, a goal on the twin's layer is the twin's, the search steps between the two at an
    /// entry open to both at no cost, and the route keeps a waypoint at each entry it steps at,
    /// each waypoint with its leg's layer (04-capabilities/navigation.md, A route crosses at an
    /// entry). Its caller counts its work against the tick's.
    pub(crate) fn plan(
        &mut self,
        walkable: Walkable<'_>,
        start: Vec3,
        goal: Vec3,
        waypoints: &mut PlannedLegs,
    ) -> Planned {
        if let Some(unit) = walkable.ignores {
            let (cells, runs) = (&mut self.excused, &mut self.excused_runs);
            (walkable.clearance).excuse(walkable.statics, (unit, goal), cells, runs);
        }
        let planned = self.plan_excused(walkable, start, goal, waypoints);
        for run in self.excused_runs.drain(..) {
            for cell in run {
                self.excused[cell / 64] &= !(1 << (cell % 64));
            }
        }
        planned
    }

    /// Plans the route, as `plan` says, with the cells the walker passes marked.
    fn plan_excused(
        &mut self,
        walkable: Walkable<'_>,
        start: Vec3,
        goal: Vec3,
        waypoints: &mut PlannedLegs,
    ) -> Planned {
        debug_assert!(walkable.short.is_none() || walkable.twin.is_none());
        if walkable.twin.is_some() {
            assert_eq!(
                self.marks.len(),
                2 * self.cells_count,
                "a planner across the decks numbers two layers' cells"
            );
        }
        waypoints.clear();
        let grid = walkable.clearance.grid();
        let asked = grid.clamp(goal);
        // A held walker's goal is the area's point nearest it, which the route reaches short of
        // the goal asked (04-capabilities/navigation.md, A person's routes stay in the play area).
        let goal = walkable.area.map_or(asked, |area| area.clamp(asked));
        let held_short = goal != asked;
        self.mark_blockers(walkable);
        let mut work = 1;
        let side = match walkable.twin {
            Some(twin) if twin.takes(goal) => LayerSide::Twin,
            _ => LayerSide::Own,
        };
        let at_goal = walkable.on(side);
        let clear = !at_goal.blocks_counting(Segment::new(goal, goal), &mut work);
        let mut from = grid.nearest_cell(start);
        // A goal the walker sees, by the test a route's smoothing makes of a line, is the route,
        // with no search of cells, so a walker in a gap no open cell holds walks to it
        // (04-capabilities/navigation.md, A route in sight is a line).
        if side == LayerSide::Own && clear && {
            work += 1;
            !walkable.blocks_counting(Segment::new(start, goal), &mut work)
        } {
            waypoints.push(goal, walkable.clearance.walker().layer);
            return Planned {
                #[cfg(test)]
                cost: Self::estimate(
                    Self::place(grid, from),
                    Self::place(grid, grid.nearest_cell(goal)),
                ),
                expanded: 0,
                work,
                reached: !held_short,
                through: false,
            };
        }
        // A short route stays in its window, where the regions, made over the whole grid, do not
        // tell what it reaches; a start with no open cell beside it reaches nothing they hold.
        let mut leaves = walkable.reach(LayerSide::Own, from);
        // A long route from deep in blocked cells, as a walker pushed into a gap narrower than its
        // clearance stands, leaves from the open cell nearest it, as it does from one beside it
        // (04-capabilities/navigation.md, A route leaves a blocked start).
        if leaves.is_empty()
            && walkable.short.is_none()
            && let Some(open) = self.nearest_open_where(walkable, start, &mut work, |_| true)
        {
            from = open;
            leaves = walkable.reach(LayerSide::Own, open);
        }
        let long = walkable.short.is_none() && !leaves.is_empty();
        // The nearest reached cell on the goal's side, or on the walker's own when the twin's
        // reaches none.
        let nearest = |planner: &mut Self, work: &mut u32| {
            let on_side = walkable.nearest(side, leaves, goal, (&mut planner.nearest, &mut *work));
            on_side.map(|cell| (side, cell)).or_else(|| {
                let own = (side == LayerSide::Twin).then(|| {
                    walkable.nearest(LayerSide::Own, leaves, goal, (&mut planner.nearest, work))
                });
                own.flatten().map(|cell| (LayerSide::Own, cell))
            })
        };
        let target = if clear {
            Some((side, grid.nearest_cell(goal)))
        } else if long {
            nearest(self, &mut work)
        } else {
            let open = self.nearest_open_where(walkable, goal, &mut work, |_| true);
            open.map(|cell| (LayerSide::Own, cell))
        };
        let Some(mut target) = target else {
            return Planned {
                #[cfg(test)]
                cost: 0,
                expanded: 0,
                work,
                reached: false,
                through: false,
            };
        };
        let replaced = long
            && !(target.0 == LayerSide::Own && Self::is_set(&self.excused, target.1))
            && !leaves.meets(walkable.reach(target.0, target.1));
        if replaced {
            target =
                nearest(self, &mut work).expect("a start with a reachable set has a cell in it");
        }
        let to = self.node(target.0, target.1);
        self.routes += 1;
        let search = Search {
            to: Some(to),
            at: Some(Self::place(grid, target.1)),
            seen: 2 * self.routes,
            done: 2 * self.routes + 1,
        };
        self.open.clear();
        self.marks[from] = search.seen;
        self.costs[from] = 0;
        self.came_from[from] = Self::number(from);
        let estimate = Self::estimate(Self::place(grid, from), Self::place(grid, target.1));
        self.open.push(estimate, estimate, Self::number(from));
        self.expanded.clear();
        let mut found = false;
        while let Some(node) = self.open.pop() {
            let at = node as usize;
            if self.marks[at] == search.done {
                continue;
            }
            self.marks[at] = search.done;
            self.expanded.push(node);
            if at == to {
                found = true;
                break;
            }
            self.expand(walkable, at, search);
        }
        // A search that fails ends on the expanded cell nearest the goal, by its center's
        // distance, then its cost, then its number: a cell's cost is final once it is expanded.
        let end = if found {
            to
        } else {
            let key = |node: u32| {
                let at = node as usize;
                (
                    grid.center_distance(self.of_node(at).1, goal),
                    self.costs[at],
                    node,
                )
            };
            let nearest = self.expanded.iter().copied().min_by_key(|&node| key(node));
            nearest.map_or(from, |node| node as usize)
        };
        self.cells.clear();
        let mut at = end;
        self.cells.push(Self::number(at));
        while at != from {
            at = self.came_from[at] as usize;
            self.cells.push(Self::number(at));
        }
        let reached = found && clear && !replaced && !held_short;
        let through = walkable.crowd.is_some_and(|crowd| {
            let own = self.cells.iter().map(|&node| node as usize);
            own.filter(|&node| node < self.cells_count)
                .any(|cell| crowd.of(cell) > 0)
        });
        let last = if reached {
            goal
        } else {
            grid.center(self.of_node(end).1, goal.y)
        };
        work += self.smooth(walkable, start, last, waypoints);
        let expanded = Self::number(self.expanded.len());
        Planned {
            #[cfg(test)]
            cost: self.costs[end],
            expanded,
            work: work + expanded,
            reached,
            through,
        }
    }

    /// Whether a walker on `walkable` goes along `segment` with nothing in its way, as a route's
    /// smoothing tests a line, with the test's work.
    pub(crate) fn sees(&self, walkable: Walkable<'_>, segment: Segment) -> Scan<bool> {
        let mut work = 1;
        let blocked = walkable.blocks_counting(segment, &mut work);
        Scan {
            found: !blocked,
            work,
        }
    }

    /// Writes into `waypoints` the route's cells from `start` to `last`, at its height, keeping
    /// only those where the straight line on from the waypoint before would be blocked, each run
    /// of one layer's cells tested on its layer, and the cell of each step between layers, where
    /// the leg of one layer ends; its work, a line tested and each cell the walls' test visited.
    fn smooth(
        &self,
        walkable: Walkable<'_>,
        start: Vec3,
        last: Vec3,
        waypoints: &mut PlannedLegs,
    ) -> u32 {
        let grid = walkable.clearance.grid();
        let y = last.y;
        let side = |index: usize| self.of_node(self.cells[index] as usize).0;
        let point = |index: usize| match index {
            0 => last,
            _ => grid.center(self.of_node(self.cells[index] as usize).1, y),
        };
        let mut tests = 0;
        let mut anchor = self.cells.len() - 1;
        let mut from = start;
        while anchor > 0 {
            let on = side(anchor);
            let walk = walkable.on(on);
            let layer = walk.clearance.walker().layer;
            // The run of this layer's cells ends at the first cell before a step to the other.
            let mut end = anchor;
            while end > 0 && side(end - 1) == on {
                end -= 1;
            }
            let pushed = waypoints.points().len();
            while anchor > end {
                let mut next = anchor - 1;
                while next > end && {
                    tests += 1;
                    !walk.blocks_counting(Segment::new(from, point(next - 1)), &mut tests)
                } {
                    next -= 1;
                }
                from = point(next);
                waypoints.push(from, layer);
                anchor = next;
            }
            if end > 0 {
                // A step to the other layer: the leg on this one ends on the step's cell.
                if waypoints.points().len() == pushed {
                    from = point(end);
                    waypoints.push(from, layer);
                }
                anchor = end - 1;
            }
        }
        if waypoints.is_empty() {
            let layer = walkable.on(side(0)).clearance.walker().layer;
            waypoints.push(last, layer);
        }
        tests
    }

    /// Marks the window cells a short route's blockers block for the clearance's walker, and
    /// those the friends it crosses hold: those whose centers come closer to one than the two
    /// radii together. Each row's run of a body's cells is cut to the window before it is marked.
    fn mark_blockers(&mut self, walkable: Walkable<'_>) {
        let Some(short) = walkable.short else {
            return;
        };
        let grid = walkable.clearance.grid();
        let radius = walkable.clearance.walker().radius;
        let words = short.window.cells().div_ceil(64);
        for (overlay, bodies) in [
            (&mut self.overlay, short.blockers),
            (&mut self.crossed, short.crossed),
        ] {
            overlay.clear();
            overlay.resize(words, 0);
            for body in bodies {
                body.spans_closer(grid, radius.get(), |cells| {
                    Self::mark(overlay, grid, short.window, cells);
                });
            }
        }
    }

    /// Whether a friend a short route on `walkable` crosses holds the cell at `column` and `row`.
    fn crosses(&self, walkable: Walkable<'_>, [column, row]: [usize; 2]) -> bool {
        walkable.short.is_some_and(|short| {
            short.window.contains(column, row)
                && Self::is_set(&self.crossed, short.window.local(column, row))
        })
    }

    /// Marks in `overlay` the cells of `cells`, a run of one row of `grid`, that `window` holds.
    fn mark(overlay: &mut [u64], grid: &Grid, window: Window, cells: Range<usize>) {
        let columns = grid.columns();
        let row = cells.start / columns;
        if row < window.low[1] || window.high[1] < row {
            return;
        }
        let first = (cells.start % columns).max(window.low[0]);
        let end = ((cells.end - 1) % columns).min(window.high[0]);
        for column in first..=end {
            let local = window.local(column, row);
            overlay[local / 64] |= 1 << (local % 64);
        }
    }

    /// Whether a walker on `walkable` may stand in the cell at `column` and `row`: one of the grid,
    /// and of a short route's window, that neither a static body, a blocker nor a unit hemmed in
    /// its price walls blocks.
    fn passable(
        (overlay, excused): (&[u64], Option<&[u64]>),
        walkable: Walkable<'_>,
        column: usize,
        row: usize,
    ) -> bool {
        let grid = walkable.clearance.grid();
        if column >= grid.columns() || row >= grid.rows() {
            return false;
        }
        if let Some(short) = walkable.short {
            if !short.window.contains(column, row) {
                return false;
            }
            let local = short.window.local(column, row);
            if overlay[local / 64] & (1 << (local % 64)) != 0 {
                return false;
            }
        }
        let cell = row * grid.columns() + column;
        (walkable.clearance.open(cell) || excused.is_some_and(|cells| Self::is_set(cells, cell)))
            && !walkable.crowd.is_some_and(|crowd| crowd.walls(cell))
    }

    const fn is_set(cells: &[u64], cell: usize) -> bool {
        cells[cell / 64] & (1 << (cell % 64)) != 0
    }

    /// Reaches the cells around the node `at` a walker may stand in on its layer, and the search's
    /// target whether it may or not, and at an entry open to both the walker and its twin the
    /// same cell on the other's, more cheaply than before, in a fixed order.
    fn expand(&mut self, walkable: Walkable<'_>, at: usize, search: Search) {
        let (side, cell) = self.of_node(at);
        let walk = walkable.on(side);
        let grid = walk.clearance.grid();
        let columns = grid.columns();
        let (column, row) = (cell % columns, cell / columns);
        let excused = (side == LayerSide::Own).then_some(&*self.excused);
        // A held walker in its area steps to none of the cells past it.
        let held = walkable.area.filter(|area| area.holds(column, row));
        let kept = |column: usize, row: usize| held.is_none_or(|area| area.holds(column, row));
        let open = |column: usize, row: usize| {
            kept(column, row) && Self::passable((&self.overlay, excused), walk, column, row)
        };
        // Each straight cell is tested once: a diagonal step needs the two beside it open too.
        let straight = [(0, -1), (-1, 0), (1, 0), (0, 1)]
            .map(|(dx, dz)| open(column.wrapping_add_signed(dx), row.wrapping_add_signed(dz)));
        let side_open = |dx: isize, dz: isize| match (dx, dz) {
            (0, -1) => straight[0],
            (-1, 0) => straight[1],
            (1, 0) => straight[2],
            (0, 1) => straight[3],
            _ => unreachable!("a straight step"),
        };
        let mut reached = [None; 9];
        for (slot, (dx, dz)) in [
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ]
        .into_iter()
        .enumerate()
        {
            let (x, z) = (column.wrapping_add_signed(dx), row.wrapping_add_signed(dz));
            let inside = x < columns && z < grid.rows();
            let entered =
                inside && kept(x, z) && Some(self.node(side, z * columns + x)) == search.to;
            let diagonal = dx != 0 && dz != 0;
            if !entered
                && !(if diagonal {
                    open(x, z)
                } else {
                    side_open(dx, dz)
                })
            {
                continue;
            }
            let step = if diagonal {
                if !side_open(dx, 0) || !side_open(0, dz) {
                    continue;
                }
                Self::DIAGONAL
            } else {
                Self::STRAIGHT
            };
            reached[slot] = Some((self.node(side, z * columns + x), [x, z], step));
        }
        if let Some(twin) = walkable.twin
            && twin.steps(cell)
        {
            let other = match side {
                LayerSide::Own => LayerSide::Twin,
                LayerSide::Twin => LayerSide::Own,
            };
            if walkable.on(other).clearance.open(cell) {
                reached[8] = Some((self.node(other, cell), [column, row], 0));
            }
        }
        for (next, place, step) in reached.into_iter().flatten() {
            let price = match self.of_node(next) {
                (LayerSide::Own, cell) => {
                    let crossed = self.crosses(walkable, place);
                    walkable.crowd.map_or(0, |crowd| crowd.of(cell))
                        + if crossed { CrowdCosts::MOVABLE } else { 0 }
                }
                (LayerSide::Twin, _) => 0,
            };
            let cost = self.costs[at] + step + price;
            let mark = self.marks[next];
            if mark == search.done || (mark == search.seen && self.costs[next] <= cost) {
                continue;
            }
            self.marks[next] = search.seen;
            self.costs[next] = cost;
            self.came_from[next] = Self::number(at);
            let estimate = search.at.map_or(0, |at| Self::estimate(place, at));
            self.open
                .push(cost + estimate, estimate, Self::number(next));
        }
    }

    /// The column and row of `cell`.
    const fn place(grid: &Grid, cell: usize) -> [usize; 2] {
        [cell % grid.columns(), cell / grid.columns()]
    }

    /// The octile distance between the cells at `a` and `b`, each its column and row: diagonal
    /// steps while both axes differ, then straight ones.
    fn estimate(a: [usize; 2], b: [usize; 2]) -> u32 {
        let dx = a[0].abs_diff(b[0]);
        let dz = a[1].abs_diff(b[1]);
        let (long, short) = (dx.max(dz), dx.min(dz));
        Self::STRAIGHT * Self::number(long - short) + Self::DIAGONAL * Self::number(short)
    }

    fn number(cell: usize) -> u32 {
        u32::try_from(cell).expect("a grid has at most 2²² cells")
    }
}

/// The map's install builds it, of the map's walkers.
impl Cache for RoutePlanner {
    fn installed(_: &World) -> Option<Self> {
        None
    }

    fn clear(&mut self) {
        *self = Self::of_cells(self.cells_count, self.marks.len() / self.cells_count);
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::route_planner::RoutePlanner;

    impl RoutePlanner {
        /// The searches run so far.
        pub const fn searches(&self) -> u64 {
            self.routes
        }
    }
}

#[cfg(test)]
mod tests;
