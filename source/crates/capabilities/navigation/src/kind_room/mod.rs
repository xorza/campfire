use std::ops::Range;

use campfire_geometry::{Grid, Placed};
use campfire_math::{Distance, Num};

use crate::cell_widths::CellWidths;
use crate::room_rule::RoomRule;
use crate::walker::Walker;

/// How the pathing grid draws one kind of walker's clearance: the lattice of points it stands at,
/// a cell's center each, the reach every static body keeps from it, and, for a room of whole
/// cells, the cells round each point its room takes (04-capabilities/navigation.md, A walker's
/// room may be whole cells).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct KindRoom {
    lattice: Grid,
    reach: Distance,
    cells: Option<CellRoom>,
}

/// A room of whole cells of `grid`, the map's pathing cells: a point's room takes the cells from
/// `below` before its own to `above` after it, along x and along z, its own the cell whose center
/// or low corner it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CellRoom {
    grid: Grid,
    below: usize,
    above: usize,
}

impl KindRoom {
    /// The room of `walker` on `grid` by `rule`: of its radius on the grid's cells; or a square of
    /// whole cells as wide as `rule` makes its diameter, centered on a cell for an odd width and
    /// on a cell's low corner for an even one, as Zero Hour's `getRadiusAndCenter` centers it, its
    /// reach half its width, how near its own point a body may come when its cells are clear.
    pub(crate) fn new(grid: Grid, rule: &RoomRule, walker: Walker) -> Self {
        match rule {
            RoomRule::Radius => Self {
                lattice: grid,
                reach: walker.radius,
                cells: None,
            },
            RoomRule::Cells(widths) => {
                let width = widths.width(walker.radius);
                let lattice = if width % 2 == 0 { grid.corners() } else { grid };
                let cells = i64::try_from(width).expect("a width within the widest");
                let half = Num::from_bits(grid.cell().to_bits() * cells / 2);
                Self {
                    lattice,
                    reach: Distance::new(half).expect("a cell is positive"),
                    cells: Some(CellRoom {
                        grid,
                        below: width / 2,
                        above: (width - 1) / 2,
                    }),
                }
            }
        }
    }

    /// The points it stands at, each a cell's center.
    pub(crate) const fn lattice(&self) -> &Grid {
        &self.lattice
    }

    /// How near its point a static body may come: its radius, or half its room's width.
    pub(crate) const fn reach(&self) -> Distance {
        self.reach
    }

    /// How far past a body's bound the points it blocks may lie: its reach, or a room's cells and
    /// the two each body's covered cells may reach past its bound, so two bodies whose bounds lie
    /// more than both apart block no point together.
    pub(crate) fn margin(&self) -> Num {
        match self.cells {
            None => self.reach.get(),
            Some(room) => {
                let cells = i64::try_from(room.below + room.above + 2).expect("a few cells");
                Num::from_bits(room.grid.cell().to_bits() * cells)
            }
        }
    }

    /// Calls `mark` with each row's run of the points of its lattice that `body` blocks, rows in
    /// order: those closer to it than its reach, or those whose room holds a cell it covers.
    pub(crate) fn body_runs(&self, body: Placed, mut mark: impl FnMut(Range<usize>)) {
        match self.cells {
            None => self.lattice.body_spans_closer(body, self.reach.get(), mark),
            Some(room) => room.body_runs(body, &mut mark),
        }
    }

    /// Marks in `cells`, of its lattice, the points the walls block: of the map's cells
    /// `blocked`, those closer than its reach to a blocked cell's square; or those whose room
    /// holds a blocked cell or one off the grid, as Zero Hour's `checkDestination` refuses a
    /// cell past the map.
    pub(crate) fn walls(&self, blocked: Option<&[u64]>, cells: &mut [u64]) {
        match (self.cells, blocked) {
            (None, None) => {}
            (None, Some(blocked)) => {
                Self::clear_of(&self.lattice, blocked, self.reach.get(), cells);
            }
            (Some(room), blocked) => room.walls(blocked, cells),
        }
    }

    /// Marks in `cells` the clearance of `blocked` for a walker of `radius` on `grid`: each blocked
    /// cell, and each cell whose center comes closer than `radius` to a blocked cell's square,
    /// exactly. A center `i` columns and `j` rows from a cell lies `(2|i| − 1)` half cells from its
    /// square along x, or none at `i` = 0, and the same along z.
    fn clear_of(grid: &Grid, blocked: &[u64], radius: Num, cells: &mut [u64]) {
        let half = i128::from(grid.cell().to_bits());
        let reach = (2 * i128::from(radius.to_bits())).pow(2);
        let off = |index: usize| {
            let index = i128::try_from(index).expect("a cell of the grid");
            (half * (2 * index - 1).max(0)).pow(2)
        };
        // The half width of the stencil's row `j` rows off, for each `j` it reaches.
        let mut widths: Vec<usize> = Vec::new();
        while off(widths.len()) < reach {
            let row = off(widths.len());
            let mut width = 0;
            while row + off(width + 1) < reach {
                width += 1;
            }
            widths.push(width);
        }
        let (columns, rows) = (grid.columns(), grid.rows());
        for cell in (0..grid.cells()).filter(|&cell| blocked[cell / 64] & (1 << (cell % 64)) != 0) {
            cells[cell / 64] |= 1 << (cell % 64);
            let (column, row) = (cell % columns, cell / columns);
            for (off, &width) in widths.iter().enumerate() {
                let low = column.saturating_sub(width);
                let high = (column + width).min(columns - 1);
                for near in [row.checked_sub(off), Some(row + off).filter(|&z| z < rows)] {
                    for near in near
                        .into_iter()
                        .flat_map(|z| (low..=high).map(move |x| z * columns + x))
                    {
                        cells[near / 64] |= 1 << (near % 64);
                    }
                }
            }
        }
    }
}

impl CellRoom {
    /// The points whose rooms take it, along one axis, of a cell at `index` of `size`: from
    /// `above` before it to `below` after it, within the grid.
    fn points_of(&self, index: usize, size: usize) -> [usize; 2] {
        [
            index.saturating_sub(self.above),
            (index + self.below).min(size - 1),
        ]
    }

    /// Calls `mark` with each row's run of the points whose rooms hold a cell `body` covers, rows
    /// in order: a point's row `r` takes the covered rows from `r − below` to `r + above`, so it
    /// is whole once row `r + above` is read, and the last rows read keep, in a ring, the first
    /// and last column each covers, none for a row it skips.
    fn body_runs(&self, body: Placed, mark: &mut impl FnMut(Range<usize>)) {
        let (columns, rows) = (self.grid.columns(), self.grid.rows());
        let span = self.below + self.above + 1;
        let mut ring: [Option<[usize; 2]>; CellWidths::MOST] = [None; CellWidths::MOST];
        let mut read: Option<[usize; 2]> = None;
        let mut emit = |point: usize, read: [usize; 2], ring: &[Option<[usize; 2]>]| {
            if point < self.above || point - self.above >= rows {
                return;
            }
            let row = point - self.above;
            let from = row.saturating_sub(self.below).max(read[0]);
            let to = (row + self.above).min(read[1]);
            let covered = (from..=to).filter_map(|z| ring[z % span]);
            let Some([low, high]) = covered.reduce(|[a, b], [c, d]| [a.min(c), b.max(d)]) else {
                return;
            };
            let ([first, _], [_, last]) =
                (self.points_of(low, columns), self.points_of(high, columns));
            mark(row * columns + first..row * columns + last + 1);
        };
        self.grid.body_covers(body, |run| {
            let z = run.start / columns;
            let columns_of = [run.start % columns, (run.end - 1) % columns];
            let [first, next] = read.map_or([z, z], |[first, last]| [first, last + 1]);
            debug_assert!(next <= z, "the covered rows come in order");
            for skipped in next..z {
                ring[skipped % span] = None;
                emit(skipped, [first, skipped], &ring);
            }
            ring[z % span] = Some(columns_of);
            read = Some([first, z]);
            // The point row `z − above` takes no row past `z`.
            emit(z, [first, z], &ring);
        });
        if let Some(read @ [_, last]) = read {
            for point in last + 1..=last + self.above + self.below {
                emit(point, read, &ring);
            }
        }
    }

    /// Marks in `cells` the points whose rooms hold a cell of `blocked` or a cell off the grid.
    fn walls(&self, blocked: Option<&[u64]>, cells: &mut [u64]) {
        let (columns, rows) = (self.grid.columns(), self.grid.rows());
        let off = |index: usize, size: usize| index < self.below || index + self.above >= size;
        for point in 0..self.grid.cells() {
            if off(point % columns, columns) || off(point / columns, rows) {
                cells[point / 64] |= 1 << (point % 64);
            }
        }
        let Some(blocked) = blocked else {
            return;
        };
        for cell in
            (0..self.grid.cells()).filter(|&cell| blocked[cell / 64] & (1 << (cell % 64)) != 0)
        {
            let [first, last] = self.points_of(cell % columns, columns);
            let [low, high] = self.points_of(cell / columns, rows);
            for point in (low..=high).flat_map(|row| (first..=last).map(move |x| row * columns + x))
            {
                cells[point / 64] |= 1 << (point % 64);
            }
        }
    }
}

#[cfg(test)]
mod tests;
