use std::collections::VecDeque;
use std::num::NonZeroUsize;
use std::ops::Range;

use bevy::ecs::resource::Resource;
use bevy::math::{Vec2, Vec3};
use campfire_client_files::{ListScorch, ScorchMarks};

use crate::view::effects::particle_quads::GroupQuads;
use crate::view::ground_heights::{GridSpan, GroundHeights};
use crate::view::view_dice::ViewDice;

/// The scorches the effects marked the ground with (effects-left.md, A scorch is a mark of the
/// ground), the oldest first, at most the marks' most, as `W3DScorch` keeps them, and the quads
/// they draw as.
#[derive(Resource, Debug)]
pub(crate) struct ScorchRun {
    marks: ScorchMarks,
    scorches: VecDeque<Scorch>,
    dice: ViewDice,
    quads: GroupQuads,
}

/// A scorch: its centre on the ground plane, the engine's `x` and `z`, its radius, and its cell.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Scorch {
    at: Vec2,
    radius: f32,
    cell: usize,
}

/// The lattice a scorch lies over: the samples of the ground's grid whose cells meet its square,
/// or, over level ground at 0 of no grid, its square's corners.
#[derive(Debug)]
struct Lattice<'a> {
    ground: Option<&'a GroundHeights>,
    span: GridSpan,
    low: Vec2,
    high: Vec2,
}

impl ScorchRun {
    /// No scorch yet, of the marks `marks`, their cells drawn from `seed`.
    pub(crate) fn new(marks: ScorchMarks, seed: u64) -> Self {
        Self {
            scorches: VecDeque::with_capacity(usize::from(marks.most)),
            marks,
            dice: ViewDice::new(seed),
            quads: GroupQuads::default(),
        }
    }

    /// Marks the ground under `at` with `scorch`, of a cell drawn from its first to its last; the
    /// oldest goes past the marks' most (`W3DScorch::addScorch`).
    pub(crate) fn add(&mut self, scorch: ListScorch, at: Vec3) {
        let cells = usize::from(scorch.last - scorch.first) + 1;
        let drawn = self
            .dice
            .below(NonZeroUsize::new(cells).expect("a scorch has a cell"));
        if self.scorches.len() >= usize::from(self.marks.most) {
            self.scorches.pop_front();
        }
        self.scorches.push_back(Scorch {
            at: Vec2::new(at.x, at.z),
            radius: scorch.radius,
            cell: usize::from(scorch.first) + drawn,
        });
    }

    /// Writes the quads of its scorches over `ground`, the newest first, each a mesh over the
    /// lattice under its square, the marks' lift above it, its cell's texture running linearly
    /// across the square and on past it, white, each cell split as the ground's; a scorch whose
    /// lattice would take the vertices past the marks' most ends the writing, and one of no cell
    /// on the ground is passed over (`W3DScorch::updateScorches`).
    pub(crate) fn build(&mut self, ground: Option<&GroundHeights>) {
        let quads = &mut self.quads;
        quads.positions.clear();
        quads.uvs.clear();
        quads.colors.clear();
        quads.indices.clear();
        let most = usize::try_from(self.marks.vertices).expect("a u32 fits usize");
        for scorch in self.scorches.iter().rev() {
            let reach = Vec2::splat(scorch.radius);
            let lattice = Lattice::of(ground, scorch.at - reach, scorch.at + reach);
            let GridSpan { columns, rows } = &lattice.span;
            if columns.len() < 2 || rows.len() < 2 {
                continue;
            }
            if quads.positions.len() + columns.len() * rows.len() > most {
                break;
            }
            let cell = self.marks.cells[scorch.cell];
            let [low, high] = [Vec2::from(cell.low), Vec2::from(cell.high)];
            let first = u32::try_from(quads.positions.len()).expect("the vertices fit u32");
            for row in rows.clone() {
                for column in columns.clone() {
                    let point = lattice.point(column, row);
                    let across = (Vec2::new(point.x, point.z) - lattice.low) / (2.0 * reach);
                    quads
                        .positions
                        .push([point.x, point.y + self.marks.lift, point.z]);
                    quads.uvs.push((low + (high - low) * across).to_array());
                    quads.colors.push([1.0; 4]);
                }
            }
            let width = u32::try_from(columns.len()).expect("a lattice's columns fit u32");
            let index = |column: usize, row: usize| {
                let [column, row] = [column - columns.start, row - rows.start]
                    .map(|at| u32::try_from(at).expect("a lattice fits u32"));
                first + row * width + column
            };
            for row in Self::cells(rows) {
                for column in Self::cells(columns) {
                    let corners = [
                        index(column, row),
                        index(column + 1, row),
                        index(column + 1, row + 1),
                        index(column, row + 1),
                    ];
                    // Counter-clockwise seen from above, `x` along the cell's first side and `z`
                    // along its last.
                    let [a, b, c, d] = corners;
                    let triangles = if lattice.is_flipped(column, row) {
                        [a, d, b, b, d, c]
                    } else {
                        [a, c, b, a, d, c]
                    };
                    quads.indices.extend_from_slice(&triangles);
                }
            }
        }
    }

    /// The cells between the samples of `samples`, by their first.
    const fn cells(samples: &Range<usize>) -> Range<usize> {
        samples.start..samples.end - 1
    }

    /// Its quads, which its mesh takes and gives its last build's for.
    pub(crate) const fn quads_mut(&mut self) -> &mut GroupQuads {
        &mut self.quads
    }
}

impl<'a> Lattice<'a> {
    /// The lattice under the square from `low` to `high` over `ground`.
    fn of(ground: Option<&'a GroundHeights>, low: Vec2, high: Vec2) -> Self {
        let span = ground.map_or(
            GridSpan {
                columns: 0..2,
                rows: 0..2,
            },
            |ground| ground.span(low, high),
        );
        Self {
            ground,
            span,
            low,
            high,
        }
    }

    /// The point of the sample of `column` and `row`.
    fn point(&self, column: usize, row: usize) -> Vec3 {
        if let Some(ground) = self.ground {
            return ground.point(column, row);
        }
        let corner = |at: usize, low: f32, high: f32| if at == 0 { low } else { high };
        let x = corner(column, self.low.x, self.high.x);
        Vec3::new(x, 0.0, corner(row, self.low.y, self.high.y))
    }

    /// Whether the cell from the sample of `column` and `row` splits from its corner 1 to 3.
    fn is_flipped(&self, column: usize, row: usize) -> bool {
        self.ground
            .is_some_and(|ground| ground.is_flipped(column, row))
    }
}

#[cfg(test)]
pub(crate) mod reach_in {
    use bevy::math::Vec2;

    use crate::view::effects::scorch_run::ScorchRun;

    impl ScorchRun {
        /// The centres of its scorches, the oldest first.
        pub(crate) fn places(&self) -> Vec<Vec2> {
            self.scorches.iter().map(|scorch| scorch.at).collect()
        }
    }
}

#[cfg(test)]
mod tests;
