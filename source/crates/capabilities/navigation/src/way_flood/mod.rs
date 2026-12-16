use campfire_geometry::Placed;
use campfire_math::{Num, Vec3};

use crate::kind_room::KindRoom;
use crate::walled_cells::WalkerWalls;

/// The cells of a window of the pathing grid round a search for room that a kind of walker
/// reaches from the window's sides within the map, along the cells' sides as its routes step,
/// among the walls and the bodies that stand, each blocking the cells the pathing grid's clearance
/// blocks; and whether a body the search would place leaves each of them reached. Kept by the
/// script view's column, so a search allocates nothing once its buffers have grown
/// (04-capabilities/navigation.md, A base keeps a way for each kind of walker).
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

/// A window of the pathing grid: its first column and row of the lattice of the room of the
/// walker it is flooded for, how many of each it holds, and which of its sides, low x, high x, low
/// z and high z, a flood starts from: those within the map, past which a way may go on, or all
/// four when none is.
#[derive(Debug, Clone, Copy)]
struct Window {
    room: KindRoom,
    low: [usize; 2],
    size: [usize; 2],
    sides: [bool; 4],
}

impl WayFlood {
    /// Begins a flood of the lattice of `walker`'s room over the points within `extent` of
    /// `center`, the lattice's nearest point and as many as `extent` reaches into on each side,
    /// and one more, clamped to the lattice, with the points the walls block it from blocked.
    pub(crate) fn begin(&mut self, walker: WalkerWalls<'_>, center: Vec3, extent: Num) {
        let grid = *walker.room.lattice();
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
        let inside = [
            low[0] > 0,
            low[0] + size[0] < ends[0],
            low[1] > 0,
            low[1] + size[1] < ends[1],
        ];
        let window = Window {
            room: walker.room,
            low,
            size,
            sides: if inside.contains(&true) {
                inside
            } else {
                [true; 4]
            },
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

    /// Whether the walker reaches the cell of its lattice `position` stands in, as a walker spawned
    /// there stands at its point; not one past the window.
    pub(crate) fn reaches(&self, position: Vec3) -> bool {
        let window = self.window.expect("a flood begun");
        window
            .at(position)
            .is_some_and(|at| self.reached[at / 64] & (1 << (at % 64)) != 0)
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
    /// The place in the window of the cell `position` stands in; none past the window.
    fn at(&self, position: Vec3) -> Option<usize> {
        let cell = self.room.lattice().cell_of(position)?;
        let columns = self.room.lattice().columns();
        let [column, row] = [cell % columns, cell / columns];
        let column = column
            .checked_sub(self.low[0])
            .filter(|&at| at < self.size[0])?;
        let row = row
            .checked_sub(self.low[1])
            .filter(|&at| at < self.size[1])?;
        Some(row * self.size[0] + column)
    }

    /// Sets in `cells`, the window's, those `body` blocks the walker from.
    fn mark(&self, body: Placed, cells: &mut [u64]) {
        let columns = self.room.lattice().columns();
        let window = self.low[0]..self.low[0] + self.size[0];
        self.room.body_runs(body, |run| {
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
    /// cell of the sides it starts from reaches, step by step along their sides.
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
        let [low_x, high_x, low_z, high_z] = self.sides;
        for column in 0..columns {
            if low_z {
                visit(column, reached, stack);
            }
            if high_z {
                visit((rows - 1) * columns + column, reached, stack);
            }
        }
        for row in 0..rows {
            if low_x {
                visit(row * columns, reached, stack);
            }
            if high_x {
                visit(row * columns + columns - 1, reached, stack);
            }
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
