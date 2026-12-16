use campfire_math::Vec3;

use crate::route_planner::{RoutePlanner, Scan, Walkable};
use crate::segment::Segment;

impl RoutePlanner {
    /// The cell a walker on `walkable` may stand in whose center is nearest `goal`, ties to the
    /// lower number; `None` with none. Rings of cells around the goal's go outward, each by its
    /// edge alone, until a ring's centers must lie farther than the nearest found, as a center
    /// `k` rings out is at least `k − ½` cells off, or the rings leave the cells a walker may
    /// stand in: the grid, or a short route's window. So a search visits each cell of those once
    /// at most, each counted in `work`.
    pub(crate) fn nearest_open(&self, walkable: Walkable<'_>, goal: Vec3) -> Scan<Option<usize>> {
        let mut work = 0;
        let found = self.nearest_open_where(walkable, goal, &mut work, |_| true);
        Scan { found, work }
    }

    /// The first cell a walker on `walkable` may stand in that `accepts` takes, of the square
    /// spiral of `cells` cells about the cell of `start`, that cell first, then rings outward, each
    /// a step along a column, one along a row, two back along the column, two back along the row,
    /// and so on, as Zero Hour's `adjustToLandingDestination` walks its cells; each cell counted in
    /// `work`, one off the grid among them.
    pub(crate) fn spiral_open_where(
        &self,
        walkable: Walkable<'_>,
        start: Vec3,
        (cells, work): (usize, &mut u32),
        accepts: impl Fn(usize) -> bool,
    ) -> Option<usize> {
        let grid = walkable.clearance.grid();
        let columns = grid.columns();
        let first = grid.nearest_cell(start);
        let index = |at: usize| i64::try_from(at).expect("a grid's cells fit an i64");
        let (mut column, mut row) = (index(first % columns), index(first / columns));
        let mut visit = |column: i64, row: i64| {
            *work += 1;
            let (column, row) = (usize::try_from(column).ok()?, usize::try_from(row).ok()?);
            let cell = row * columns + column;
            (Self::passable((&self.overlay, Some(&self.excused)), walkable, column, row)
                && accepts(cell))
            .then_some(cell)
        };
        let mut left = cells;
        if left == 0 {
            return None;
        }
        left -= 1;
        if let Some(cell) = visit(column, row) {
            return Some(cell);
        }
        let mut delta = 1;
        let mut sign = 1;
        loop {
            for along_column in [true, false] {
                for _ in 0..delta {
                    if left == 0 {
                        return None;
                    }
                    left -= 1;
                    if along_column {
                        column += sign;
                    } else {
                        row += sign;
                    }
                    if let Some(cell) = visit(column, row) {
                        return Some(cell);
                    }
                }
            }
            delta += 1;
            sign = -sign;
        }
    }

    /// The cell `nearest_open` gives of those `accepts` takes too.
    pub(crate) fn nearest_open_where(
        &self,
        walkable: Walkable<'_>,
        goal: Vec3,
        work: &mut u32,
        accepts: impl Fn(usize) -> bool,
    ) -> Option<usize> {
        let grid = walkable.clearance.grid();
        let columns = grid.columns();
        let (low, high) = walkable.short.map_or_else(
            || ([0, 0], [columns - 1, grid.rows() - 1]),
            |short| (short.window.low, short.window.high),
        );
        let middle = grid.nearest_cell(goal);
        let (column, row) = (middle % columns, middle / columns);
        let rings = [
            column.abs_diff(low[0]),
            column.abs_diff(high[0]),
            row.abs_diff(low[1]),
            row.abs_diff(high[1]),
        ];
        let rings = rings.into_iter().max().expect("four distances");
        let cell = u128::from(grid.cell().to_bits().unsigned_abs());
        let mut best: Option<(u128, usize)> = None;
        let mut visit = |best: &mut Option<(u128, usize)>, x: usize, z: usize| {
            *work += 1;
            let at = z * columns + x;
            if !Self::passable((&self.overlay, Some(&self.excused)), walkable, x, z) || !accepts(at)
            {
                return;
            }
            let candidate = (grid.center_distance(at, goal), at);
            if best.is_none_or(|best| candidate < best) {
                *best = Some(candidate);
            }
        };
        for ring in 0..=rings {
            if let Some((distance, _)) = best
                && ring > 0
            {
                let least = (2 * ring as u128 - 1) * cell;
                if least * least > distance {
                    break;
                }
            }
            let left = column.checked_sub(ring).filter(|&x| x >= low[0]);
            let right = Some(column + ring).filter(|&x| x <= high[0] && ring > 0);
            let across = column.saturating_sub(ring).max(low[0])..=(column + ring).min(high[0]);
            for z in row.saturating_sub(ring).max(low[1])..=(row + ring).min(high[1]) {
                if z.abs_diff(row) == ring {
                    for x in across.clone() {
                        visit(&mut best, x, z);
                    }
                } else {
                    for x in left.into_iter().chain(right) {
                        visit(&mut best, x, z);
                    }
                }
            }
        }
        best.map(|(_, at)| at)
    }

    /// Where a walker of `walkable` stands for `position`: `position` itself when nothing blocks it
    /// there, else the center of the nearest cell it may stand in, at `position`'s height, as a
    /// route's goal gives way; `None` on a grid with no such cell.
    pub(crate) fn stand_at(&self, walkable: Walkable<'_>, position: Vec3) -> Scan<Option<Vec3>> {
        let mut work = 1;
        if !walkable.blocks_counting(Segment::new(position, position), &mut work) {
            return Scan {
                found: Some(position),
                work,
            };
        }
        let cell = self.nearest_open_where(walkable, position, &mut work, |_| true);
        let grid = walkable.clearance.grid();
        Scan {
            found: cell.map(|cell| grid.center(cell, position.y)),
            work,
        }
    }
}
