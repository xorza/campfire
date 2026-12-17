use std::ops::Range;

use bevy::math::{Vec2, Vec3};

use crate::view::effects::particle_quads::GroupQuads;
use crate::view::ground_heights::{GridSpan, GroundHeights};

/// The lattice a square of the ground lies over, as `W3DScorch` and a projected decal lay one:
/// the samples of the ground's grid whose cells meet the square, or, over level ground at 0 of no
/// grid, the square's corners.
#[derive(Debug)]
pub(crate) struct GroundLattice<'a> {
    ground: Option<&'a GroundHeights>,
    span: GridSpan,
    low: Vec2,
    high: Vec2,
}

/// How a lattice lays its square: its lift over the ground, its texture's coordinates at the
/// square's low corner and its high, running on past them linearly, and its color, linear.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LaidSquare {
    pub(crate) lift: f32,
    pub(crate) uv: [Vec2; 2],
    pub(crate) color: [f32; 4],
}

impl<'a> GroundLattice<'a> {
    /// The lattice under the square from `low` to `high` over `ground`, the engine's `x` and `z`.
    pub(crate) fn of(ground: Option<&'a GroundHeights>, low: Vec2, high: Vec2) -> Self {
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

    /// The vertices it lays: none for a square of no cell on the ground.
    pub(crate) fn vertices(&self) -> usize {
        let GridSpan { columns, rows } = &self.span;
        if columns.len() < 2 || rows.len() < 2 {
            return 0;
        }
        columns.len() * rows.len()
    }

    /// Writes its mesh into `quads` as `laid` lays it, each cell split as the ground's; a lattice
    /// of no vertex writes none.
    pub(crate) fn lay(&self, quads: &mut GroupQuads, laid: LaidSquare) {
        if self.vertices() == 0 {
            return;
        }
        let GridSpan { columns, rows } = &self.span;
        let [low, high] = laid.uv;
        let first = u32::try_from(quads.positions.len()).expect("the vertices fit u32");
        for row in rows.clone() {
            for column in columns.clone() {
                let point = self.point(column, row);
                let across = (Vec2::new(point.x, point.z) - self.low) / (self.high - self.low);
                quads
                    .positions
                    .push([point.x, point.y + laid.lift, point.z]);
                quads.uvs.push((low + (high - low) * across).to_array());
                quads.colors.push(laid.color);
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
                let triangles = if self.is_flipped(column, row) {
                    [a, d, b, b, d, c]
                } else {
                    [a, c, b, a, d, c]
                };
                quads.indices.extend_from_slice(&triangles);
            }
        }
    }

    /// The cells between the samples of `samples`, by their first.
    const fn cells(samples: &Range<usize>) -> Range<usize> {
        samples.start..samples.end - 1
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
