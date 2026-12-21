use std::ops::{Range, RangeInclusive};

use campfire_common::NamedEnum;
use campfire_geometry::Shape;
use campfire_math::{Flat, Num, Rounding, Vec3};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::GroundError;
use crate::map::ground::cell_line::CellLine;
use crate::map::height_grid::HeightGrid;
use crate::map::lowered_sample::LoweredSample;

/// The diagonal every cell of a map's ground splits on, between its corners 0 to 3 at the
/// samples `(u, v)`, `(u + 1, v)`, `(u + 1, v + 1)` and `(u, v + 1)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, NamedEnum)]
pub enum CellSplit {
    /// From corner 0 to 2.
    #[default]
    #[name = "0_2"]
    ZeroTwo,
    /// From corner 1 to 3.
    #[name = "1_3"]
    OneThree,
}

/// Written and read as serde's derive does a unit variant, by its name in data.
impl Serialize for CellSplit {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.serialize_member(serializer)
    }
}

impl<'de> Deserialize<'de> for CellSplit {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::deserialize_member(deserializer)
    }
}

/// The span of a ground's coarse cells: squares of `cell` meters that start at `from` and run
/// toward `to` on each axis, `[x, z]`, as many as cover the span.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoarseSpan {
    pub cell: Num,
    pub from: [Num; 2],
    pub to: [Num; 2],
}

/// The ground of a map, as the sim measures it (04-capabilities/00-overview.md, The sim's ground is
/// the map's height grid): flat at height 0, or its height grid, each cell split on the map's one
/// diagonal, with the highest sample of each coarse cell. Package data, not state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ground(Option<Heights>);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Heights {
    grid: HeightGrid,
    split: CellSplit,
    coarse: CoarseCells,
}

/// The coarse cells of a span, each axis's own way, and the highest sample of each, in steps,
/// row after row.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CoarseCells {
    span: CoarseSpan,
    counts: [u32; 2],
    highest: Vec<u8>,
}

/// A span's coarse cells over a grid, checked: the span, the grid's own cells for none, and
/// their count on each axis.
#[derive(Debug, Clone, Copy)]
struct Coarse {
    span: CoarseSpan,
    counts: [u32; 2],
}

impl Ground {
    /// Whether `grid` makes a ground with the coarse cells of `span`, as `new` checks it, and
    /// builds none, as an import checks a map the engine's load will build.
    pub fn check(grid: &HeightGrid, span: Option<CoarseSpan>) -> Result<(), GroundError> {
        Self::coarse(grid, span).map(drop)
    }

    /// The coarse cells of `span` over `grid`, or the grid's own cells with none, and their count
    /// on each axis; an error as `new` gives it.
    fn coarse(grid: &HeightGrid, span: Option<CoarseSpan>) -> Result<Coarse, GroundError> {
        let span = span.unwrap_or_else(|| CoarseSpan {
            cell: grid.cell(),
            from: grid.origin(),
            to: grid.far_corner(),
        });
        if span.cell < grid.cell() {
            return Err(GroundError::CoarseCell);
        }
        if (0..2).any(|axis| span.from[axis] == span.to[axis]) {
            return Err(GroundError::CoarseSpan);
        }
        let within = |[x, z]: [Num; 2]| Vec3::new(x, Num::ZERO, z).within_bound();
        if span.cell > Vec3::BOUND || !within(span.from) || !within(span.to) {
            return Err(GroundError::CoarseBound);
        }
        let [across, along] = [0, 1].map(|axis| {
            let length =
                i128::from(span.to[axis].to_bits()) - i128::from(span.from[axis].to_bits());
            Rounding::Ceiling.divide(length.abs(), i128::from(span.cell.to_bits()))
        });
        let samples = i128::from(grid.columns()) * i128::from(grid.rows());
        if across * along > samples {
            return Err(GroundError::CoarseCount);
        }
        let [Ok(across), Ok(along)] = [across, along].map(u32::try_from) else {
            return Err(GroundError::CoarseCount);
        };
        Ok(Coarse {
            span,
            counts: [across, along],
        })
    }

    /// The ground of `grid`, split on `split`, with the coarse cells of `span`, or the grid's own
    /// cells with none; an error for a span whose cell is smaller than the grid's, so a square may
    /// hold no sample, that spans nothing on an axis, that lies past the world's bound, so its
    /// arithmetic cannot overflow, or of more cells than the grid has samples, so its table is
    /// never larger than the grid it is of. A span may reach past the grid: a
    /// square there holds the samples of the grid's edge, as the original's height past its grid
    /// is its clamped sample (`getClipHeight`).
    pub fn new(
        grid: HeightGrid,
        split: CellSplit,
        span: Option<CoarseSpan>,
    ) -> Result<Self, GroundError> {
        let Coarse { span, counts } = Self::coarse(&grid, span)?;
        let highest = Self::highest(&grid, span, counts);
        Ok(Self(Some(Heights {
            grid,
            split,
            coarse: CoarseCells {
                span,
                counts,
                highest,
            },
        })))
    }

    /// The highest sample of each coarse cell of `span`, `counts` of them on each axis, over
    /// `grid`, in steps, row after row.
    fn highest(grid: &HeightGrid, span: CoarseSpan, counts: [u32; 2]) -> Vec<u8> {
        let mut highest = Vec::with_capacity(counts[0] as usize * counts[1] as usize);
        for row in 0..counts[1] {
            for column in 0..counts[0] {
                highest.push(Self::highest_of(grid, span, [column, row]));
            }
        }
        highest
    }

    /// The highest sample over `grid` of the coarse cell `[column, row]` of `span`, in steps.
    fn highest_of(grid: &HeightGrid, span: CoarseSpan, cell: [u32; 2]) -> u8 {
        let [columns, rows] =
            [0, 1].map(|axis| Self::samples_within(grid, axis, span.square(axis, cell[axis])));
        let mut high = 0;
        for at in rows {
            for across in columns.clone() {
                high = high.max(grid.sample(across, at));
            }
        }
        high
    }

    /// Its height grid; none on a flat ground.
    pub const fn grid(&self) -> Option<&HeightGrid> {
        match &self.0 {
            Some(heights) => Some(&heights.grid),
            None => None,
        }
    }

    /// Lowers each of `samples` to its height where that lies below its own, and finds again the
    /// highest of each coarse cell whose highest one went lower; a sample as low already stays, so
    /// the samples a match lowered make the ground it stands on, from the map's or from one that
    /// holds some of them already.
    pub(crate) fn lower(&mut self, samples: &[LoweredSample]) {
        let Some(Heights { grid, coarse, .. }) = &mut self.0 else {
            debug_assert!(samples.is_empty(), "a flat ground has no sample to lower");
            return;
        };
        for &LoweredSample { index, height } in samples {
            let was = grid.samples()[index as usize];
            if height >= was {
                continue;
            }
            grid.lower(index, height);
            let sample = [index % grid.columns(), index / grid.columns()];
            let [columns, rows] = [0, 1].map(|axis| coarse.holding(grid, axis, sample[axis]));
            for row in rows {
                for column in columns.clone() {
                    let at = row as usize * coarse.counts[0] as usize + column as usize;
                    // A cell whose highest stands above the sample's old height holds it still.
                    if coarse.highest[at] == was {
                        coarse.highest[at] = Self::highest_of(grid, coarse.span, [column, row]);
                    }
                }
            }
        }
    }

    /// The samples a building of `shape` at `center` lowers, as `TerrainLogic::flattenTerrain`
    /// flattens the ground under a structure (04-capabilities/00-overview.md, A building flattens
    /// the ground under it), pushed to `lowered`: the samples under it, a box's within it or on its
    /// edge, a circle's closer than its radius, take the mean of their heights rounded half up, a
    /// box's no higher than the floor of its center's height, in steps; each of them and its eight
    /// neighbours on the grid that stands higher goes down to it. None on a flat ground or under no
    /// sample.
    pub(crate) fn flatten(&self, center: Vec3, shape: Shape, lowered: &mut Vec<LoweredSample>) {
        let Some(Heights { grid, .. }) = &self.0 else {
            return;
        };
        let extent = shape.extent();
        let [columns, rows] = [0, 1].map(|axis| {
            let at = [center.x, center.z][axis];
            Self::samples_within(grid, axis, [at - extent[axis], at + extent[axis]])
        });
        let point = |column: u32, row: u32| {
            let at = |axis: usize, index: u32| {
                grid.origin()[axis]
                    + grid
                        .cell()
                        .checked_mul_int(index.into())
                        .expect("a sample within the world's bound")
            };
            Vec3::new(at(0, column), Num::ZERO, at(1, row))
        };
        let under = |at: Vec3| match shape {
            Shape::Box(body) => body.holds(center, at),
            Shape::Circle(radius) => {
                let off = Flat::ground(at) - Flat::ground(center);
                let radius = u128::from(radius.get().to_bits().unsigned_abs());
                off.length_squared() < radius * radius
            }
        };
        let mut sum = 0_u64;
        let mut count = 0_u64;
        for row in rows.clone() {
            for column in columns.clone() {
                if under(point(column, row)) {
                    sum += u64::from(grid.sample(column, row));
                    count += 1;
                }
            }
        }
        if count == 0 {
            return;
        }
        // The mean rounded half up, `⌊sum / count + 1/2⌋`, exactly.
        let mean = (2 * sum + count) / (2 * count);
        let mut height = u8::try_from(mean).expect("a mean of samples is a sample");
        if let Shape::Box(_) = shape {
            let at = i128::from(self.height(center.x, center.z).to_bits());
            let floor = Rounding::Floor.divide(at, i128::from(grid.step().to_bits()));
            height = height.min(u8::try_from(floor).expect("a height on the grid is a sample"));
        }
        let last = [grid.columns() - 1, grid.rows() - 1];
        for row in rows {
            for column in columns.clone() {
                if !under(point(column, row)) {
                    continue;
                }
                let near = |index: u32, last: u32| index.saturating_sub(1)..=(index + 1).min(last);
                for at in near(row, last[1]) {
                    for across in near(column, last[0]) {
                        if grid.sample(across, at) > height {
                            let index = at * grid.columns() + across;
                            lowered.push(LoweredSample { index, height });
                        }
                    }
                }
            }
        }
    }

    /// The ground's height at the ground plane's `x` and `z`: the height of the triangle of its
    /// cell that holds the point, computed from the cell's samples in one step and rounded once,
    /// and past the grid the height of its nearest point.
    pub fn height(&self, x: Num, z: Num) -> Num {
        let Some(Heights { grid, split, .. }) = &self.0 else {
            return Num::ZERO;
        };
        let cell = i128::from(grid.cell().to_bits());
        let [column, row, across, along] = {
            let at = |axis: usize, value: Num, count: u32| {
                let last = cell * (i128::from(count) - 1);
                let offset = (i128::from(value.to_bits())
                    - i128::from(grid.origin()[axis].to_bits()))
                .clamp(0, last);
                let index = (offset / cell).min(i128::from(count) - 2);
                [index, offset - index * cell]
            };
            let [column, across] = at(0, x, grid.columns());
            let [row, along] = at(1, z, grid.rows());
            [column, row, across, along]
        };
        let sample = |column: i128, row: i128| {
            let index = |value: i128| u32::try_from(value).expect("an index on the grid");
            i128::from(grid.sample(index(column), index(row)))
        };
        let [h0, h1, h2, h3] = [
            sample(column, row),
            sample(column + 1, row),
            sample(column + 1, row + 1),
            sample(column, row + 1),
        ];
        // The height in steps, times the cell: each triangle's plane through its three samples.
        let scaled = match split {
            CellSplit::ZeroTwo if across >= along => {
                h0 * cell + across * (h1 - h0) + along * (h2 - h1)
            }
            CellSplit::ZeroTwo => h0 * cell + along * (h3 - h0) + across * (h2 - h3),
            CellSplit::OneThree if across + along <= cell => {
                h0 * cell + across * (h1 - h0) + along * (h3 - h0)
            }
            CellSplit::OneThree => {
                h2 * cell + (cell - across) * (h3 - h2) + (cell - along) * (h1 - h2)
            }
        };
        let bits = Rounding::NearestEven.divide(i128::from(grid.step().to_bits()) * scaled, cell);
        Num::from_bits(i64::try_from(bits).expect("a ground within the world's bound"))
    }

    /// The highest of the coarse cells a line of the ground plane from `a` to `b`, `[x, z]` each,
    /// crosses, from `a`'s cell to `b`'s by Bresenham's walk over the cells' indices, as Zero
    /// Hour's `PartitionManager::iterateCellsAlongLine` walks them, a cell off the coarse cells
    /// skipped; none when it crosses none, and 0 on a flat ground.
    pub fn highest_along(&self, a: [Num; 2], b: [Num; 2]) -> Option<Num> {
        let Some(Heights { grid, coarse, .. }) = &self.0 else {
            return Some(Num::ZERO);
        };
        let [start, end] =
            [a, b].map(|point| [0, 1].map(|axis| coarse.span.index(axis, point[axis])));
        let mut highest: Option<u8> = None;
        let counts = coarse.counts.map(i64::from);
        Self::walk(start, end, counts, |at| {
            if let Some(cell) = coarse.highest_at(at) {
                highest = Some(highest.map_or(cell, |high| high.max(cell)));
            }
        });
        highest.map(|steps| {
            grid.step()
                .checked_mul_int(steps.into())
                .expect("a grid's highest sample lies within the world's bound")
        })
    }

    /// Calls `visit` with each cell of Bresenham's walk from the cell `start` to `end`, both
    /// included, as `CellLine` walks it, only those whose index on the larger delta's axis lies
    /// in `0..counts`.
    fn walk(start: [i64; 2], end: [i64; 2], counts: [i64; 2], mut visit: impl FnMut([i64; 2])) {
        let line = CellLine::new(start, end);
        for taken in line.within(counts) {
            visit(line.at(taken));
        }
    }

    /// Whether the line in space from `from` to `to` clears the ground: no cell of the height
    /// grid that Bresenham's walk crosses from `from`'s cell toward `to`'s, the last not among
    /// them, has its highest corner more than `slack` above the line's height there, which climbs
    /// from `from`'s by an equal share each step, as Zero Hour's
    /// `BaseHeightMapRenderObjClass::isClearLineOfSight` walks it with the heights in the world's
    /// scale (04-capabilities/00-overview.md, The line is the ground's). The walk ends at the first
    /// cell off the grid, and a flat ground clears every line.
    pub fn clear_line(&self, from: Vec3, to: Vec3, slack: Num) -> bool {
        let Some(Heights { grid, .. }) = &self.0 else {
            return true;
        };
        let cells = [grid.columns(), grid.rows()].map(|count| i64::from(count) - 1);
        let [start, end] = [from, to].map(|point| {
            let at = [point.x, point.z];
            [0, 1].map(|axis| Self::cell_of(grid, axis, at[axis]))
        });
        let line = CellLine::new(start, end);
        let steps = line.steps();
        let [low, high] = [from.y, to.y].map(|y| i128::from(y.to_bits()));
        let [step, slack] = [grid.step(), slack].map(|value| i128::from(value.to_bits()));
        for taken in 0..steps {
            let at = line.at(taken);
            if (0..2).any(|axis| !(0..cells[axis]).contains(&at[axis])) {
                break;
            }
            let [column, row] = at.map(|index| u32::try_from(index).expect("a cell on the grid"));
            let corners = [(0, 0), (1, 0), (0, 1), (1, 1)];
            let highest = corners
                .into_iter()
                .map(|(across, along)| grid.sample(column + across, row + along))
                .max()
                .expect("a cell has four corners");
            // The line's height here is `low + (high − low) · taken / steps`, compared exactly.
            let above = i128::from(highest) * step - slack - low;
            if above * steps > (high - low) * taken {
                return false;
            }
        }
        true
    }

    /// The index on `axis` of the grid's cell that holds `value`, from the samples `index` to
    /// `index + 1`, a point on a cell's edge in the cell it starts.
    fn cell_of(grid: &HeightGrid, axis: usize, value: Num) -> i64 {
        let offset = i128::from(value.to_bits()) - i128::from(grid.origin()[axis].to_bits());
        let index = Rounding::Floor.divide(offset, i128::from(grid.cell().to_bits()));
        i64::try_from(index).expect("a cell's index within the world's bound")
    }

    /// The indices of the samples on `axis` whose coordinates lie in `square`, both ends
    /// included, clamped to the grid.
    fn samples_within(
        grid: &HeightGrid,
        axis: usize,
        [low, high]: [Num; 2],
    ) -> RangeInclusive<u32> {
        let origin = i128::from(grid.origin()[axis].to_bits());
        let cell = i128::from(grid.cell().to_bits());
        let count = i128::from([grid.columns(), grid.rows()][axis]);
        let first = Rounding::Ceiling
            .divide(i128::from(low.to_bits()) - origin, cell)
            .clamp(0, count - 1);
        let last = Rounding::Floor
            .divide(i128::from(high.to_bits()) - origin, cell)
            .clamp(0, count - 1);
        let index = |value: i128| u32::try_from(value).expect("an index on the grid");
        index(first)..=index(last)
    }
}

impl CoarseCells {
    /// The indices on `axis` of the coarse cells that hold the sample of index `sample` there, as
    /// `Ground::highest` takes each cell's samples: at most two within the grid, as a square's
    /// edges are inclusive, and every one past the grid's edge for a sample on it.
    fn holding(&self, grid: &HeightGrid, axis: usize, sample: u32) -> Range<u32> {
        let count = self.counts[axis];
        let ascending = self.span.to[axis] >= self.span.from[axis];
        // The samples of the cell `order`-th along the axis, as each cell's are in no lower
        // place than the one before, both ends.
        let along = |order: u32| {
            let index = if ascending { order } else { count - 1 - order };
            Ground::samples_within(grid, axis, self.span.square(axis, index))
        };
        let low = first_holding(count, |order| *along(order).end() >= sample);
        let high = first_holding(count, |order| *along(order).start() > sample);
        if ascending {
            low..high
        } else {
            count - high..count - low
        }
    }
}

/// The first of `0..count` that `holds`, or `count` for none, of a `holds` that holds of each
/// after one it holds of, by bisection.
fn first_holding(count: u32, holds: impl Fn(u32) -> bool) -> u32 {
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = low + (high - low) / 2;
        if holds(middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    low
}

impl CoarseSpan {
    /// The index on `axis` of the coarse cell that holds `value`, counted from `from` toward `to`,
    /// a point on a cell's edge in the cell it starts.
    fn index(&self, axis: usize, value: Num) -> i64 {
        let offset = i128::from(value.to_bits()) - i128::from(self.from[axis].to_bits());
        let toward = if self.to[axis] >= self.from[axis] {
            offset
        } else {
            -offset
        };
        let index = Rounding::Floor.divide(toward, i128::from(self.cell.to_bits()));
        i64::try_from(index).expect("a coarse cell's index within the world's bound")
    }

    /// The low and high coordinates on `axis` of the coarse cells of index `index`.
    fn square(&self, axis: usize, index: u32) -> [Num; 2] {
        let edge = |count: u32| {
            let length = self
                .cell
                .checked_mul_int(count.into())
                .expect("a coarse cell on the grid");
            if self.to[axis] >= self.from[axis] {
                self.from[axis] + length
            } else {
                self.from[axis] - length
            }
        };
        let [near, far] = [edge(index), edge(index + 1)];
        [near.min(far), near.max(far)]
    }
}

impl CoarseCells {
    /// The highest sample, in steps, of the coarse cell at the indices `at`; none off the cells.
    fn highest_at(&self, [column, row]: [i64; 2]) -> Option<u8> {
        let column = u32::try_from(column)
            .ok()
            .filter(|&column| column < self.counts[0])?;
        let row = u32::try_from(row)
            .ok()
            .filter(|&row| row < self.counts[1])?;
        Some(self.highest[row as usize * self.counts[0] as usize + column as usize])
    }
}

mod cell_line;

#[cfg(test)]
mod tests;
