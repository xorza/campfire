use campfire_geometry::{Grid, Placed};
use campfire_math::{Num, Vec3};

use crate::walled_cells::WalkerWalls;

/// The cells of a window of the pathing grid round a search for room that a kind of walker
/// reaches from the window's edge, along the cells' sides as its routes step, among the
/// walls and the bodies that stand, each blocking the cells the pathing grid's clearance blocks;
/// and whether a body the search would place leaves each of them reached. Kept by the script
/// view's column, so a search allocates nothing once its buffers have grown
/// (04-capabilities/navigation.md, A base keeps a way for its widest walker).
#[derive(Debug, Default)]
pub(crate) struct WayFlood {
    window: Option<Window>,
    /// The window's cells the walls and the bodies block, one bit a cell, row by row.
    blocked: Vec<u64>,
    /// The window's cells the walker reaches from its edge.
    reached: Vec<u64>,
    /// The same of a body a search would place, among the others.
    trial: Vec<u64>,
    trial_reached: Vec<u64>,
    /// The cells a flood has yet to step from.
    stack: Vec<usize>,
}

/// A window of the pathing grid: its first column and row, and how many of each it holds; and
/// the radius of the walker it is flooded for.
#[derive(Debug, Clone, Copy)]
struct Window {
    grid: Grid,
    radius: Num,
    low: [usize; 2],
    size: [usize; 2],
}

impl WayFlood {
    /// Begins a flood of `grid` for `walker` over the cells within `extent` of `center`, the cell
    /// of the grid's nearest point and as many cells as `extent` reaches into on each side, and
    /// one more, clamped to the grid, with the cells the walls block it from blocked.
    pub(crate) fn begin(&mut self, grid: Grid, walker: WalkerWalls<'_>, center: Vec3, extent: Num) {
        let columns = grid.columns();
        let cell = grid.nearest_cell(center);
        let middle = [cell % columns, cell / columns];
        let cells = extent
            .to_bits()
            .unsigned_abs()
            .div_ceil(grid.cell().to_bits().unsigned_abs());
        let half = usize::try_from(cells)
            .unwrap_or(usize::MAX)
            .saturating_add(1);
        let ends = [columns, grid.rows()];
        let low = middle.map(|at| at.saturating_sub(half));
        let size = [0, 1].map(|axis| {
            let high = middle[axis].saturating_add(half).min(ends[axis] - 1);
            high - low[axis] + 1
        });
        let window = Window {
            grid,
            radius: walker.walker.radius.get(),
            low,
            size,
        };
        let words = (size[0] * size[1]).div_ceil(64);
        self.blocked.clear();
        self.blocked.resize(words, 0);
        for row in 0..size[1] {
            for column in 0..size[0] {
                let cell = (low[1] + row) * columns + low[0] + column;
                if walker.walled[cell / 64] & (1 << (cell % 64)) != 0 {
                    let at = row * size[0] + column;
                    self.blocked[at / 64] |= 1 << (at % 64);
                }
            }
        }
        self.window = Some(window);
    }

    /// Blocks the cells of the window `body`, a body that stands, blocks the walker from.
    pub(crate) fn block(&mut self, body: Placed) {
        let window = self.window.expect("a flood begun");
        window.mark(body, &mut self.blocked);
    }

    /// Floods the window from its edge, once every body that stands is blocked.
    pub(crate) fn settle(&mut self) {
        let window = self.window.expect("a flood begun");
        window.flood(&self.blocked, &mut self.reached, &mut self.stack);
    }

    /// Whether `body`, placed among the bodies blocked, leaves every cell the walker reached
    /// still reached, but those it blocks itself.
    pub(crate) fn keeps_way(&mut self, body: Placed) -> bool {
        let window = self.window.expect("a flood begun");
        self.trial.clone_from(&self.blocked);
        window.mark(body, &mut self.trial);
        // A cell no way reached, blocked, cuts no way.
        let cuts = |(at, &trial): (usize, &u64)| trial & !self.blocked[at] & self.reached[at] != 0;
        if !self.trial.iter().enumerate().any(cuts) {
            return true;
        }
        window.flood(&self.trial, &mut self.trial_reached, &mut self.stack);
        (self
            .reached
            .iter()
            .zip(&self.trial)
            .zip(&self.trial_reached))
        .all(|((&reached, &trial), &kept)| reached & !trial & !kept == 0)
    }
}

impl Window {
    /// Sets in `cells`, the window's, those `body` blocks the walker from.
    fn mark(&self, body: Placed, cells: &mut [u64]) {
        let columns = self.grid.columns();
        let window = self.low[0]..self.low[0] + self.size[0];
        self.grid.body_spans_closer(body, self.radius, |run| {
            let Some(row) = (run.start / columns).checked_sub(self.low[1]) else {
                return;
            };
            if row >= self.size[1] {
                return;
            }
            let (start, end) = (run.start % columns, (run.end - 1) % columns + 1);
            for column in start.max(window.start)..end.min(window.end) {
                let at = row * self.size[0] + column - self.low[0];
                cells[at / 64] |= 1 << (at % 64);
            }
        });
    }

    /// Writes into `reached` the cells of the window open in `blocked` that a walk from an open
    /// cell of its edge reaches, step by step along their sides.
    fn flood(&self, blocked: &[u64], reached: &mut Vec<u64>, stack: &mut Vec<usize>) {
        let [columns, rows] = self.size;
        reached.clear();
        reached.resize(blocked.len(), 0);
        debug_assert!(stack.is_empty(), "no flood is under way");
        let open = |at: usize| blocked[at / 64] & (1 << (at % 64)) == 0;
        let visit = |at: usize, reached: &mut [u64], stack: &mut Vec<usize>| {
            if open(at) && reached[at / 64] & (1 << (at % 64)) == 0 {
                reached[at / 64] |= 1 << (at % 64);
                stack.push(at);
            }
        };
        for column in 0..columns {
            visit(column, reached, stack);
            visit((rows - 1) * columns + column, reached, stack);
        }
        for row in 0..rows {
            visit(row * columns, reached, stack);
            visit(row * columns + columns - 1, reached, stack);
        }
        while let Some(at) = stack.pop() {
            let [column, row] = [at % columns, at / columns];
            if column > 0 {
                visit(at - 1, reached, stack);
            }
            if column + 1 < columns {
                visit(at + 1, reached, stack);
            }
            if row > 0 {
                visit(at - columns, reached, stack);
            }
            if row + 1 < rows {
                visit(at + columns, reached, stack);
            }
        }
    }
}

#[cfg(test)]
mod tests;
