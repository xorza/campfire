use std::ops::Range;

use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Res, ResMut};
use bevy::math::{Vec2, Vec3};
use campfire_client_files::TerrainQuads;
use campfire_units::{HeightGrid, MatchGround};

use crate::view::float_num::FloatNum;

/// The ground's height beneath a point of a map with a heightmap, the drawn ground's
/// (02-engine-core.md, The drawn ground is the terrain's). On the grid's axes, in cells from its
/// first sample, `u` along `x` and `v` along `z`, a point's cell is its coordinates floored, and
/// the cell's two triangles meet as its terrain's quad draws them: on the diagonal from its corner
/// 0 to 2, or from 1 to 3 when the quad is flipped, its corners at the samples `(u, v)`, `(u + 1,
/// v)`, `(u + 1, v + 1)` and `(u, v + 1)`. A point off the grid takes the height of the grid's
/// nearest point, so the ground runs on level past its edge.
#[derive(Resource, Debug, Clone, PartialEq)]
pub(crate) struct GroundHeights {
    grid: HeightGrid,
    columns: usize,
    rows: usize,
    /// The first sample's point on the ground plane, `x` and `z`.
    origin: Vec2,
    cell: f32,
    step: f32,
    /// Each cell's split, row after row: whether its triangles meet on the diagonal from its
    /// corner 1 to 3.
    flips: Vec<bool>,
    /// The heights of the lowest and the highest sample, which bound where a ray meets the
    /// ground.
    lowest: f32,
    highest: f32,
}

/// The samples of a grid whose cells meet a rectangle of the ground plane, by their columns and
/// their rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GridSpan {
    pub(crate) columns: Range<usize>,
    pub(crate) rows: Range<usize>,
}

/// A triangle of the ground at a point: its height there, and its rise a metre along `x` and `z`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Plane {
    height: f32,
    slope: Vec2,
}

impl GroundHeights {
    /// The heights of `grid`, each cell split as `quads` draw it, a terrain's quads over the
    /// grid's cells; with none, each from its first sample to the one across.
    pub(crate) fn of(grid: HeightGrid, quads: Option<&TerrainQuads>) -> Self {
        let columns = grid.columns() as usize;
        let rows = grid.rows() as usize;
        let flips = match quads {
            Some(quads) => {
                debug_assert!(
                    quads.fits(grid.columns(), grid.rows()),
                    "a terrain over the grid's cells"
                );
                quads.ground.iter().map(|quad| quad.flip).collect()
            }
            None => vec![false; (columns - 1) * (rows - 1)],
        };
        let step = grid.step().float();
        let [lowest, highest] = Self::bounds(&grid, step);
        Self {
            columns,
            rows,
            origin: Vec2::from(grid.origin().map(FloatNum::float)),
            cell: grid.cell().float(),
            step,
            flips,
            lowest,
            highest,
            grid,
        }
    }

    /// The heights of the lowest and the highest sample of `grid`, `step` meters a unit.
    fn bounds(grid: &HeightGrid, step: f32) -> [f32; 2] {
        let samples = grid.samples().iter().copied();
        let height = |sample: Option<u8>| f32::from(sample.expect("a grid has samples")) * step;
        [height(samples.clone().min()), height(samples.max())]
    }

    /// Follows the match's ground where a building lowered it, as the sim's ground stands
    /// (04-capabilities/00-overview.md, A building flattens the ground under it): its samples, and
    /// the lowest and highest of them; a frame of no change leaves it unchanged.
    pub(crate) fn follow(ground: Option<Res<'_, MatchGround>>, mut heights: ResMut<'_, Self>) {
        let Some(grid) = ground
            .as_ref()
            .filter(|ground| ground.is_changed())
            .and_then(|ground| ground.grid())
        else {
            return;
        };
        if heights.grid != *grid {
            debug_assert!(
                grid.columns() == heights.grid.columns() && grid.rows() == heights.grid.rows(),
                "the match's ground is the map's grid"
            );
            let heights = &mut *heights;
            heights.grid.clone_from(grid);
            [heights.lowest, heights.highest] = Self::bounds(grid, heights.step);
        }
    }

    /// The heightmap it is of.
    pub(crate) const fn grid(&self) -> &HeightGrid {
        &self.grid
    }

    /// The ground's height beneath the engine's `x` and `z`.
    pub(crate) fn at(&self, x: f32, z: f32) -> f32 {
        self.plane(x, z).height
    }

    /// The normal of the ground's triangle beneath the engine's `x` and `z`, of unit length, its
    /// `y` up, as Zero Hour's `getLayerHeight` gives the normal of its terrain's triangle there.
    pub(crate) fn normal(&self, x: f32, z: f32) -> Vec3 {
        let Plane { slope, .. } = self.plane(x, z);
        Vec3::new(-slope.x, 1.0, -slope.y).normalize()
    }

    /// The ground's triangle beneath the engine's `x` and `z`, of the cell that holds the point
    /// clamped to the grid.
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a grid's columns and rows lie far below 2²⁴, and a clamped point's floor within them"
    )]
    fn plane(&self, x: f32, z: f32) -> Plane {
        let point = (Vec2::new(x, z) - self.origin) / self.cell;
        let last = Vec2::new((self.columns - 1) as f32, (self.rows - 1) as f32);
        let point = point.clamp(Vec2::ZERO, last);
        let column = (point.x.floor() as usize).min(self.columns - 2);
        let row = (point.y.floor() as usize).min(self.rows - 2);
        let corner = Vec2::new(column as f32, row as f32);
        self.in_cell(column, row, point - corner)
    }

    /// The triangle of the cell of `column` and `row` that holds the fractions `along` of its
    /// side, of its split: its height there and its slope.
    fn in_cell(&self, column: usize, row: usize, along: Vec2) -> Plane {
        let [h0, h1, h2, h3] = [
            self.sample(column, row),
            self.sample(column + 1, row),
            self.sample(column + 1, row + 1),
            self.sample(column, row + 1),
        ];
        let Vec2 { x: fu, y: fv } = along;
        // Its height there and its rise along each side, in samples.
        let (height, du, dv) = if self.flips[row * (self.columns - 1) + column] {
            if fu + fv <= 1.0 {
                (h0 + fu * (h1 - h0) + fv * (h3 - h0), h1 - h0, h3 - h0)
            } else {
                let height = h2 + (1.0 - fu) * (h3 - h2) + (1.0 - fv) * (h1 - h2);
                (height, h2 - h3, h2 - h1)
            }
        } else if fu >= fv {
            (h0 + fu * (h1 - h0) + fv * (h2 - h1), h1 - h0, h2 - h1)
        } else {
            (h0 + fv * (h3 - h0) + fu * (h2 - h3), h2 - h3, h3 - h0)
        };
        Plane {
            height: height * self.step,
            slope: Vec2::new(du, dv) * (self.step / self.cell),
        }
    }

    /// Where the ray from `origin` along `direction` first meets the ground, from where it falls
    /// below the highest sample to where it falls below the lowest; `None` for a ray that does
    /// not fall, or falls too slowly to meet the ground at any number. It walks the slots the ray
    /// crosses: on each axis, one before the first sample, one a cell of the grid, and one past
    /// the last sample, so a slot past the grid runs on without end, one plane, as a point off the
    /// grid takes its nearest point's height. Along a piece of the ray within one cell's
    /// triangle, or within one slot past the grid, its height over the ground is linear, so the
    /// first piece whose far end lies below the ground holds the crossing. A ray moves one way
    /// along each axis, so it crosses at most a slot a column and a slot a row, however far it
    /// runs (02-engine-core.md, A segment is clipped before it becomes cells).
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a slot clamped within the grid's, and a grid's columns and rows far below 2²⁴"
    )]
    pub(crate) fn hit(&self, origin: Vec3, direction: Vec3) -> Option<Vec3> {
        if direction.y >= 0.0 {
            return None;
        }
        let fall = |height: f32| (height - origin.y) / direction.y;
        let start = fall(self.highest).max(0.0);
        let end = fall(self.lowest).max(start);
        if !end.is_finite() {
            return None;
        }
        // The ray on the grid's axes, in cells.
        let grid = |t: f32| {
            let at = origin + direction * t;
            (Vec2::new(at.x, at.z) - self.origin) / self.cell
        };
        let pace = Vec2::new(direction.x, direction.z) / self.cell;
        let above = |t: f32| {
            let at = origin + direction * t;
            at.y - self.at(at.x, at.z)
        };
        // The last slot of each axis, past its last sample; slot 0 lies before its first, and
        // the slot `s` between is the cell `s - 1`.
        let last = [self.columns, self.rows];
        let first = grid(start);
        let mut slot = [0, 1].map(|axis| {
            let slot = (first[axis].floor() + 1.0).clamp(0.0, last[axis] as f32);
            slot as usize
        });
        let mut from = start;
        for _ in 0..self.columns + self.rows + 4 {
            // Where the ray leaves the slot: the nearest of its next edges on each axis, an edge
            // `e` at the sample `e` of the axis; never, out of a slot past the grid.
            let leave = |axis: usize| {
                let edge = if pace[axis] > 0.0 {
                    (slot[axis] < last[axis]).then_some(slot[axis])
                } else if pace[axis] < 0.0 {
                    slot[axis].checked_sub(1)
                } else {
                    None
                };
                edge.map_or(f32::INFINITY, |edge| {
                    (edge as f32 - grid(from)[axis]) / pace[axis] + from
                })
            };
            let [across, along] = [leave(0), leave(1)];
            // A float off at a slot's edge never steps the walk back.
            let to = across.min(along).min(end).max(from);
            if above(from) <= 0.0 {
                return Some(origin + direction * from);
            }
            // A cell of the grid splits where the ray crosses its diagonal.
            let mut diagonal = None;
            if (1..last[0]).contains(&slot[0]) && (1..last[1]).contains(&slot[1]) {
                let [column, row] = slot.map(|slot| slot - 1);
                let corner = Vec2::new(column as f32, row as f32);
                let flip = self.flips[row * (self.columns - 1) + column];
                let side = |t: f32| {
                    let Vec2 { x: fu, y: fv } = grid(t) - corner;
                    if flip { fu + fv - 1.0 } else { fv - fu }
                };
                let (before, after) = (side(from), side(to));
                if (before > 0.0) != (after > 0.0) {
                    diagonal = Some(from + (to - from) * before / (before - after));
                }
            }
            let mut start = from;
            for piece in diagonal.into_iter().chain([to]) {
                let (high, low) = (above(start), above(piece));
                if low <= 0.0 {
                    let t = if high > low {
                        start + (piece - start) * high / (high - low)
                    } else {
                        start
                    };
                    return Some(origin + direction * t);
                }
                start = piece;
            }
            if to >= end {
                return None;
            }
            from = to;
            // The edge it leaves by is one it has, so the next slot is one of the axis.
            let axis = usize::from(across > along);
            slot[axis] = if pace[axis] > 0.0 {
                slot[axis] + 1
            } else {
                slot[axis] - 1
            };
        }
        unreachable!("a ray crosses each column and each row of the ground once at most")
    }

    /// The samples whose cells meet the rectangle from `low` to `high`, the engine's `x` and `z`,
    /// clamped to the grid: from the sample at or before `low` to the one at or past `high` on
    /// each axis.
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a grid's columns and rows lie far below 2²⁴, and a clamped point within them"
    )]
    pub(crate) fn span(&self, low: Vec2, high: Vec2) -> GridSpan {
        debug_assert!(low.x <= high.x, "a rectangle runs up along x");
        debug_assert!(low.y <= high.y, "a rectangle runs up along z");
        let last = Vec2::new((self.columns - 1) as f32, (self.rows - 1) as f32);
        let first = ((low - self.origin) / self.cell)
            .floor()
            .clamp(Vec2::ZERO, last);
        let end = ((high - self.origin) / self.cell)
            .ceil()
            .clamp(Vec2::ZERO, last);
        GridSpan {
            columns: first.x as usize..end.x as usize + 1,
            rows: first.y as usize..end.y as usize + 1,
        }
    }

    /// The sample of `column` and `row` as a point of the ground.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a grid's columns and rows lie far below 2²⁴"
    )]
    pub(crate) fn point(&self, column: usize, row: usize) -> Vec3 {
        let at = self.origin + Vec2::new(column as f32, row as f32) * self.cell;
        Vec3::new(at.x, self.sample(column, row) * self.step, at.y)
    }

    /// Whether the cell from the sample of `column` and `row` splits on the diagonal from its
    /// corner 1 to 3.
    pub(crate) fn is_flipped(&self, column: usize, row: usize) -> bool {
        self.flips[row * (self.columns - 1) + column]
    }

    fn sample(&self, column: usize, row: usize) -> f32 {
        f32::from(self.grid.samples()[row * self.columns + column])
    }
}

#[cfg(test)]
mod tests;
