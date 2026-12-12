use std::ops::Range;

use campfire_geometry::Grid;
use campfire_math::{Num, Rounding, Vec3};

use crate::brush_map::BrushMap;
use crate::grid_looks::GridLooks;

/// The map's grid that sight reveals, how its sight looks, its brush, how many teams the match
/// holds, whether the map starts shrouded, and whether a team sees a neutral team's units that do
/// not walk where it explored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisionGrid {
    pub grid: Grid,
    pub looks: GridLooks,
    pub brush: BrushMap,
    pub teams: usize,
    pub shroud: bool,
    pub neutral_in_fog: bool,
}

impl VisionGrid {
    /// The most teams a match with vision holds, so its groups' bitmaps stay within what a map's
    /// cells times this many costs.
    pub const MAX_TEAMS: usize = 64;

    /// The most cells times teams a match with vision holds: each team's group holds a count of 4
    /// bytes on each cell of its sight and of its detection, so a map's grid takes at most
    /// 2²³ · 2 · 4 bytes, 64 MiB, of counts, as the largest grid, 2²² cells, does for two teams.
    pub const MAX_CELL_TEAMS: usize = 1 << 23;

    /// Where a sight from `position` looks from: the place, or the center of its cell on a grid
    /// that looks by cells, so a seer that moves within its cell looks as it did.
    pub(crate) fn look_from(&self, position: Vec3) -> Vec3 {
        match self.looks {
            GridLooks::Exact => position,
            GridLooks::Cells => {
                let cell = self.grid.nearest_cell(position);
                self.grid.center(cell, position.y)
            }
        }
    }

    /// Calls `reveal` with each row's run of the cells a sight of `range` from `position` reveals,
    /// rows in order: those whose centers lie within it, or on a grid that looks by cells, none
    /// for a range of 0, as Zero Hour's `Object::look` looks only past it, else the disc of the
    /// range in cells rounded up round the cell of `position`, as `doShroudReveal` reveals.
    /// `widths` is a buffer the caller keeps.
    pub(crate) fn sight_runs(
        &self,
        position: Vec3,
        range: Num,
        widths: &mut Vec<u32>,
        reveal: impl FnMut(Range<usize>),
    ) {
        match self.looks {
            GridLooks::Exact => self.grid.spans_within(position, range, reveal),
            GridLooks::Cells if range == Num::ZERO => {}
            GridLooks::Cells => {
                let cells = Rounding::Ceiling.divide(
                    i128::from(range.to_bits()),
                    i128::from(self.grid.cell().to_bits()),
                );
                // A disc past the grid's width reveals what one of its width does, which bounds
                // the buffer of its half widths.
                let widest = self.grid.columns().max(self.grid.rows());
                let radius = u32::try_from(cells.min(i128::try_from(widest).expect("a width")))
                    .expect("a radius within the grid's width");
                let cell = self.grid.nearest_cell(position);
                self.grid.cell_disc(cell, radius, widths, reveal);
            }
        }
    }
}

#[cfg(test)]
mod tests;
