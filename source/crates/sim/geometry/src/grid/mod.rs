use std::ops::{Range, RangeInclusive};

use campfire_math::{Flat, FloorRoot, I64x4, Num, Rounding, Vec3};

use crate::body_box::BodyBox;
use crate::bounds::Bounds;
use crate::cell_span::CellSpan;
use crate::halves;
use crate::placed::Placed;
use crate::polygon::Polygon;
use crate::shape::Shape;

#[cfg(feature = "internals")]
pub(crate) mod bench;

/// A map's ground grid: square cells of `cell` meters over its bounds, whole cells from their min
/// until they cover their max. Cells are numbered along x, then along z.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    cell: Num,
    bounds: Bounds,
    size: [u32; 2],
}

impl Grid {
    /// The most cells a grid holds.
    const MAX_CELLS: u64 = 1 << 22;

    /// The grid of `cell`-meter cells over `bounds`; `None` unless `cell` is positive and at most
    /// the world's bound, and the cells are at most `MAX_CELLS`.
    pub fn new(cell: Num, bounds: Bounds) -> Option<Self> {
        if cell <= Num::ZERO || cell > Vec3::BOUND {
            return None;
        }
        let (min, max) = (bounds.min(), bounds.max());
        let mut size = [0; 2];
        for axis in 0..2 {
            let span = (max[axis] - min[axis]).to_bits().unsigned_abs();
            let cells = span.div_ceil(cell.to_bits().unsigned_abs());
            size[axis] = u32::try_from(cells).ok()?;
        }
        if u64::from(size[0]) * u64::from(size[1]) > Self::MAX_CELLS {
            return None;
        }
        Some(Self { cell, bounds, size })
    }

    pub const fn bounds(&self) -> &Bounds {
        &self.bounds
    }

    pub const fn cells(&self) -> usize {
        self.size[0] as usize * self.size[1] as usize
    }

    /// The side of a cell.
    pub const fn cell(&self) -> Num {
        self.cell
    }

    /// The cells in a row, along x.
    pub const fn columns(&self) -> usize {
        self.size[0] as usize
    }

    pub const fn rows(&self) -> usize {
        self.size[1] as usize
    }

    /// The point of the bounds nearest `position` on the ground plane, at its height.
    pub fn clamp(&self, position: Vec3) -> Vec3 {
        self.bounds.clamp(position)
    }

    /// The cell of the point of the bounds nearest `position`.
    pub fn nearest_cell(&self, position: Vec3) -> usize {
        self.cell_of(self.clamp(position))
            .expect("a point of the bounds is in a cell")
    }

    /// The square of the distance from `position` to the nearest center of the cells from column
    /// and row `low` to `high`, both in, on the ground plane, in halves of a bit, exactly.
    pub fn box_distance(&self, low: [usize; 2], high: [usize; 2], position: Vec3) -> u128 {
        // Centers and positions lie within 2⁴⁸ halves of a bit, so each offset fits `i64` and
        // each square `i128`, and the wrapping steps skip the checks a release build makes.
        let at = halves::ground(position);
        let offset = |axis: usize| {
            let nearest = at[axis].clamp(
                self.center_halves(axis, low[axis]),
                self.center_halves(axis, high[axis]),
            );
            i128::from(at[axis].wrapping_sub(nearest))
        };
        let (dx, dz) = (offset(0), offset(1));
        dx.wrapping_mul(dx)
            .wrapping_add(dz.wrapping_mul(dz))
            .cast_unsigned()
    }

    /// The square of the offset along `axis`, 0 for x and 1 for z, from the center of column or
    /// row `index` to `position`, in halves of a bit, exactly: a cell's column's and row's add up
    /// to its `center_distance`.
    pub fn center_square(&self, axis: usize, index: usize, position: Vec3) -> u128 {
        let at = halves::ground(position)[axis];
        let offset = i128::from(at.wrapping_sub(self.center_halves(axis, index)));
        offset.wrapping_mul(offset).cast_unsigned()
    }

    /// The square of the distance from the center of `cell` to `position` on the ground plane, in
    /// halves of a bit, exactly.
    pub fn center_distance(&self, cell: usize, position: Vec3) -> u128 {
        let columns = self.columns();
        self.center_square(0, cell % columns, position)
            + self.center_square(1, cell / columns, position)
    }

    /// The center of column or row `index` along `axis`, in halves of a bit.
    fn center_halves(&self, axis: usize, index: usize) -> i64 {
        let index = i64::try_from(index).expect("a cell of the grid");
        let first = self.bounds.min()[axis].to_bits().wrapping_mul(2);
        first.wrapping_add(
            self.cell
                .to_bits()
                .wrapping_mul(index.wrapping_mul(2).wrapping_add(1)),
        )
    }

    /// The center of `cell` at height `y`, rounded down to a whole bit, or the point of the bounds
    /// nearest it: a cell of the last row or column may reach past them.
    pub fn center(&self, cell: usize, y: Num) -> Vec3 {
        let (column, row) = (cell % self.columns(), cell / self.columns());
        let along = |axis: usize, index: usize| {
            let index = i64::try_from(index).expect("a cell of the grid");
            let cell = self.cell.to_bits();
            Num::from_bits(self.bounds.min()[axis].to_bits() + cell * index + cell / 2)
        };
        let [x, z] = self.bounds.clamp_ground([along(0, column), along(1, row)]);
        Vec3::new(x, y, z)
    }

    /// The cell `position` stands in; `None` outside the bounds. A point on the line between two
    /// cells is in the one after it, and a point on the max edge in the last.
    pub fn cell_of(&self, position: Vec3) -> Option<usize> {
        if !self.bounds.contains(position) {
            return None;
        }
        let x = self.index(0, position.x);
        let z = self.index(1, position.z);
        Some(z * self.size[0] as usize + x)
    }

    /// The cells whose squares the inside of `area` shares a point with, touching not counted; none
    /// for an area off the grid.
    pub fn span_of(&self, area: Bounds) -> CellSpan {
        let (low, high) = (area.min(), area.max());
        let along = |axis: usize| {
            let count = self.size[axis] as usize;
            let cell = i128::from(self.cell.to_bits());
            let offset =
                |at: Num| i128::from(at.to_bits()) - i128::from(self.bounds.min()[axis].to_bits());
            let within = |at: i128| usize::try_from(at.max(0)).map_or(count, |at| at.min(count));
            let start = within(Rounding::Floor.divide(offset(low[axis]), cell));
            start..within(Rounding::Ceiling.divide(offset(high[axis]), cell)).max(start)
        };
        CellSpan::new(self.columns(), along(0), along(1))
    }

    /// Calls `reveal` with each row's run of the cells whose centers are within `radius` of
    /// `position` on the ground plane, exactly, as every range is; rows in order.
    pub fn spans_within(&self, position: Vec3, radius: Num, reveal: impl FnMut(Range<usize>)) {
        self.spans(position, radius, DiscEdge::In, reveal);
    }

    /// Calls `reveal` with each row's run of the cells of Bresenham's disc of `radius` cells round
    /// the cell `center`, clipped to the grid, rows in order, as Zero Hour's `DiscreteCircle`
    /// draws it: from `x = 0`, `y = radius` and `d = 2 · (1 − radius)`, each step takes `x` as the
    /// half width of the rows `y` off the center, then lowers `y` when `d + y > 0`, by `d −= 2y −
    /// 1` of the lowered `y`, and raises `x` when `x > d`, by `d += 2x + 1` of the raised `x`,
    /// until `y` passes 0; a row's last half width is its own. `widths` is a buffer the caller
    /// keeps.
    pub fn cell_disc(
        &self,
        center: usize,
        radius: u32,
        widths: &mut Vec<u32>,
        mut reveal: impl FnMut(Range<usize>),
    ) {
        let radius = i64::from(radius);
        widths.clear();
        widths.resize(usize::try_from(radius).expect("a radius fits usize") + 1, 0);
        let (mut x, mut y, mut d) = (0_i64, radius, 2 * (1 - radius));
        while y >= 0 {
            let row = usize::try_from(y).expect("a row of the disc");
            widths[row] = u32::try_from(x).expect("a half width within the radius");
            if d + y > 0 {
                y -= 1;
                d -= 2 * y - 1;
            }
            if x > d {
                x += 1;
                d += 2 * x + 1;
            }
        }
        let index = |at: usize| i64::try_from(at).expect("a cell of the grid");
        let [columns, rows] = [self.size[0], self.size[1]].map(i64::from);
        let [column, row] = [index(center) % columns, index(center) / columns];
        for z in (row - radius).max(0)..=(row + radius).min(rows - 1) {
            let off = usize::try_from((z - row).abs()).expect("a row of the disc");
            let half = i64::from(widths[off]);
            self.reveal_run(
                z,
                (column - half).max(0),
                (column + half).min(columns - 1),
                &mut reveal,
            );
        }
    }

    /// Calls `mark` with each row's run of the cells whose centers are closer than `radius` to
    /// `position` on the ground plane, exactly: a center at `radius` is not closer. Rows in order.
    pub fn spans_closer(&self, position: Vec3, radius: Num, mark: impl FnMut(Range<usize>)) {
        self.spans(position, radius, DiscEdge::Out, mark);
    }

    /// Calls `mark` with each row's run of the cells whose centers come closer than `reach` to
    /// `body`, exactly, as a walker of that radius may not stand in them. Rows in order.
    pub fn body_spans_closer(&self, body: Placed, reach: Num, mark: impl FnMut(Range<usize>)) {
        match &body.shape {
            Shape::Circle(radius) => self.spans_closer(body.position, reach + radius.get(), mark),
            Shape::Box(shape) => self.box_spans_closer(body.position, shape, reach, mark),
        }
    }

    /// Calls `change` with each run of the cells of `was` that `is` lacks, `Lost`, and of `is`
    /// that `was` lacks, `Gained`, none empty; each of `was` and `is` one run a row, rows in
    /// order, as the spans give them: what a body that moved counts.
    pub fn changed_runs(
        &self,
        was: &[Range<usize>],
        is: &[Range<usize>],
        mut change: impl FnMut(Range<usize>, RunChange),
    ) {
        let columns = self.columns();
        let row = |run: &Range<usize>| run.start / columns;
        debug_assert!(
            [was, is]
                .iter()
                .all(|runs| runs.is_sorted_by(|a, b| row(a) < row(b))),
            "one run a row, rows in order"
        );
        // Most moves in a tick keep a body's cells.
        if was == is {
            return;
        }
        let mut emit = |cells: Range<usize>, how| {
            if !cells.is_empty() {
                change(cells, how);
            }
        };
        let (mut old, mut new) = (was.iter().peekable(), is.iter().peekable());
        loop {
            match (old.peek().copied(), new.peek().copied()) {
                (None, None) => break,
                (Some(o), Some(n)) if row(o) == row(n) => {
                    emit(o.start..o.end.min(n.start), RunChange::Lost);
                    emit(o.start.max(n.end)..o.end, RunChange::Lost);
                    emit(n.start..n.end.min(o.start), RunChange::Gained);
                    emit(n.start.max(o.end)..n.end, RunChange::Gained);
                    old.next();
                    new.next();
                }
                (Some(o), Some(n)) if row(o) < row(n) => {
                    emit(o.clone(), RunChange::Lost);
                    old.next();
                }
                (Some(o), None) => {
                    emit(o.clone(), RunChange::Lost);
                    old.next();
                }
                (_, Some(n)) => {
                    emit(n.clone(), RunChange::Gained);
                    new.next();
                }
            }
        }
    }

    /// Calls `mark` with each row's run of the cells whose centers come closer than `reach` to
    /// `body` at `position` on the ground plane, exactly: a center at `reach` is not closer. A box
    /// and a disc round it are convex, so each row's cells are one run. Rows in order. It tests the
    /// cells by each run's ends, searched from the row before's, which a body that never moves pays
    /// only as it spawns or goes.
    pub fn box_spans_closer(
        &self,
        position: Vec3,
        body: &BodyBox,
        reach: Num,
        mut mark: impl FnMut(Range<usize>),
    ) {
        let center = halves::ground(position);
        let point = center.to_array();
        let extent = body.extent();
        // The cells whose centers lie within the rectangle grown by the reach.
        let span = |axis: usize| {
            let grow = halves::of(extent[axis]) + halves::of(reach);
            let (low, high) = (point[axis] - grow, point[axis] + grow);
            self.cells_along(axis, low, high, CellExtent::Center)
        };
        let closer = body.closer_twice(reach);
        self.runs(
            span(1),
            span(0),
            center,
            |z| closer.row(z),
            |row, x| closer.holds(row, x),
            &mut mark,
        );
    }

    /// Calls `mark` with each row's run of the cells whose squares `body`'s inside shares a point
    /// with: the cells it covers, touching not counted. Rows in order.
    pub fn body_covers(&self, body: Placed, mark: impl FnMut(Range<usize>)) {
        match &body.shape {
            Shape::Circle(radius) => self.disc_covers(body.position, radius.get(), mark),
            Shape::Box(shape) => self.box_covers(body.position, shape, mark),
        }
    }

    /// Calls `mark` with each row's run of the cells whose squares the inside of the disc of
    /// `radius` round `position` shares a point with, exactly: a square at the radius is not
    /// covered. Rows in order.
    pub fn disc_covers(&self, position: Vec3, radius: Num, mut mark: impl FnMut(Range<usize>)) {
        let center = halves::ground(position);
        let point = center.to_array();
        let reach = halves::of(radius);
        let span = |axis: usize| {
            let (low, high) = (point[axis] - reach, point[axis] + reach);
            self.cells_along(axis, low, high, CellExtent::Square)
        };
        // A square's half side is a cell in halves of a bit: the offset from the disc's center to
        // a square is its center's, less that half side, or none for a center within it.
        let half = self.cell.to_bits();
        let gap = move |offset: i64| i128::from(offset.abs().saturating_sub(half).max(0));
        let room = reach * reach;
        let row = |z: i64| room - gap(z) * gap(z);
        let hits = |rest: &i128, x: i64| gap(x) * gap(x) < *rest;
        self.runs(span(1), span(0), center, row, hits, &mut mark);
    }

    /// The grid of the same cells moved half a cell back along x and along z, the half rounded
    /// down to a whole bit: each of its cells' centers is the low corner of the same cell of this
    /// one, where a square of an even number of this grid's cells is centered.
    #[must_use]
    pub fn corners(&self) -> Self {
        let half = Num::from_bits(self.cell.to_bits() / 2);
        let [min, max] =
            [self.bounds.min(), self.bounds.max()].map(|at| at.map(|axis| axis - half));
        let bounds = Bounds::new(min, max).expect("a shift keeps the bounds' span");
        Self {
            cell: self.cell,
            bounds,
            size: self.size,
        }
    }

    /// Calls `mark` with each of its cells whose center `polygon` holds, in order; the polygon lies
    /// within the grid's bounds.
    pub fn polygon_cells(&self, polygon: &Polygon, mut mark: impl FnMut(usize)) {
        let points = polygon.points();
        let first = points[0];
        let (low, high) = points.iter().fold((first, first), |(low, high), point| {
            (
                [0, 1].map(|axis| low[axis].min(point[axis])),
                [0, 1].map(|axis| high[axis].max(point[axis])),
            )
        });
        let columns = self.index(0, low[0])..=self.index(0, high[0]);
        let rows = self.index(1, low[1])..=self.index(1, high[1]);
        for row in rows {
            for column in columns.clone() {
                let cell = row * self.columns() + column;
                if polygon.holds(self.center_twice(cell)) {
                    mark(cell);
                }
            }
        }
    }

    /// Calls `mark` with each row's run of the cells whose squares a box's inside shares a point
    /// with, `body` at `position`: the cells it covers, touching not counted. Rows in order.
    pub fn box_covers(&self, position: Vec3, body: &BodyBox, mut mark: impl FnMut(Range<usize>)) {
        let center = halves::ground(position);
        let point = center.to_array();
        let extent = body.extent();
        // The cells whose squares the rectangle meets.
        let span = |axis: usize| {
            let half = halves::of(extent[axis]);
            let (low, high) = (point[axis] - half, point[axis] + half);
            self.cells_along(axis, low, high, CellExtent::Square)
        };
        let covers = body.overlaps_square_twice(i128::from(self.cell.to_bits()));
        let hits = |&z: &i64, x: i64| covers(Flat::new(i128::from(x), i128::from(z)));
        self.runs(span(1), span(0), center, |z| z, hits, &mut mark);
    }

    /// Calls `mark` with each of `rows`' run of the cells of `columns` whose centers, as offsets
    /// from `center` in halves of a bit, `hits` holds of, given what `row` makes of the offset
    /// across of each row, for a convex shape: a row's cells are one run. Rows in order. Each
    /// offset lies within twice the world's bound, in halves of a bit, so a column's is the first
    /// column's and its steps of two cells, exact in `i64`.
    fn runs<R>(
        &self,
        rows: RangeInclusive<i128>,
        columns: RangeInclusive<i128>,
        center: Flat,
        row: impl Fn(i64) -> R,
        hits: impl Fn(&R, i64) -> bool,
        mark: &mut impl FnMut(Range<usize>),
    ) {
        let index = |value: i128| usize::try_from(value).expect("a cell of the grid");
        let center = center.to_array();
        let offset = |axis: usize, index: i128| {
            i64::try_from(self.center_twice_along(axis, index) - center[axis])
                .expect("an offset within twice the world's bound")
        };
        let (column_zero, pitch) = (offset(0, 0), 2 * self.cell.to_bits());
        let along = |column: i128| {
            let column = i64::try_from(column).expect("a cell of the grid");
            column_zero.wrapping_add(column.wrapping_mul(pitch))
        };
        let mut last = None;
        for z in rows {
            let terms = row(offset(1, z));
            let hits = |column: i128| hits(&terms, along(column));
            last = Run::of_row(*columns.start(), *columns.end(), last, hits);
            if let Some(Run { first, end }) = last {
                let start = index(z) * self.columns();
                mark(start + index(first)..start + index(end) + 1);
            }
        }
    }

    /// The runs of `spans_within`, or of `spans_closer` when a center at the reach is `Out`.
    /// Four rows a step in lanes when every square fits them, else one row at a time.
    fn spans(
        &self,
        position: Vec3,
        radius: Num,
        edge: DiscEdge,
        mut reveal: impl FnMut(Range<usize>),
    ) {
        let rows = self.disc_rows(position, radius, edge);
        if rows.fit_lanes(self.cell.to_bits()) {
            self.rows_in_lanes(&rows, &mut reveal);
        } else {
            self.rows_one_by_one(&rows, &mut reveal);
        }
    }

    /// The rows a disc of `radius` around `position` may reach, in halves of a bit.
    fn disc_rows(&self, position: Vec3, radius: Num, edge: DiscEdge) -> Rows {
        let cell = self.cell.to_bits();
        // In halves of a bit, so each cell's center, half a cell from its edge, is whole. A
        // position and `min` are within 2⁴⁴ bits of the origin and a center within 2⁴⁶, so every
        // center is within 8 bounds: 2⁴⁸ halves, which leaves i64 room for sums, and i128 for
        // squares.
        let twice = |value: Num| {
            i64::try_from(halves::of(value)).expect("a coordinate within the bound fits i64")
        };
        let reach = 2 * radius.to_bits().min(8 * Vec3::BOUND.to_bits());
        let min = self.bounds.min();
        let from = [
            twice(position.x) - twice(min[0]),
            twice(position.z) - twice(min[1]),
        ];
        Rows {
            from,
            reach,
            edge,
            first: (from[1] - reach).div_euclid(2 * cell).max(0),
            last: (from[1] + reach)
                .div_euclid(2 * cell)
                .min(i64::from(self.size[1]) - 1),
        }
    }

    fn rows_one_by_one(&self, rows: &Rows, reveal: &mut impl FnMut(Range<usize>)) {
        let cell = self.cell.to_bits();
        let Rows {
            from,
            reach,
            edge,
            first,
            last,
        } = *rows;
        for z in first..=last {
            let dz = i128::from(from[1] - cell * (2 * z + 1));
            let rest = i128::from(reach).pow(2) - i128::from(edge.cut()) - dz * dz;
            if rest < 0 {
                continue;
            }
            let half =
                i64::try_from(rest.cast_unsigned().floor_root()).expect("a root within reach");
            // A center at 2x + 1 half cells is within `half` of `from[0]`.
            let low_odd = -(half - from[0]).div_euclid(cell);
            let high_odd = (from[0] + half).div_euclid(cell);
            let low = (-(1 - low_odd).div_euclid(2)).max(0);
            let high = (high_odd - 1)
                .div_euclid(2)
                .min(i64::from(self.size[0]) - 1);
            self.reveal_run(z, low, high, reveal);
        }
    }

    /// The rows of `rows_one_by_one`, four a step. The center of column x lies within `half` of
    /// `from[0]` when x is from ⌈(from₀ − half − cell) / 2·cell⌉ to ⌊(from₀ + half − cell) /
    /// 2·cell⌋.
    fn rows_in_lanes(&self, rows: &Rows, reveal: &mut impl FnMut(Range<usize>)) {
        let cell = self.cell.to_bits();
        let Rows {
            from,
            reach,
            edge,
            first,
            last,
        } = *rows;
        let pitch = 2 * cell;
        let zero = I64x4::splat(0);
        let top = I64x4::splat(reach * reach - edge.cut());
        let along = I64x4::from_array([0, pitch, 2 * pitch, 3 * pitch]);
        let right = I64x4::splat(i64::from(self.size[0]) - 1);
        let mut z = first;
        while z <= last {
            let dz = I64x4::splat(from[1] - cell * (2 * z + 1)).wrapping_sub(along);
            let rest = top.wrapping_sub(dz.mul_narrow(dz));
            let half = I64x4::cast_signed(rest.max(zero).cast_unsigned().floor_root());
            let low = zero
                .wrapping_sub(
                    half.wrapping_add(I64x4::splat(cell - from[0]))
                        .div_euclid(pitch),
                )
                .max(zero);
            let high = half
                .wrapping_add(I64x4::splat(from[0] - cell))
                .div_euclid(pitch)
                .min(right);
            let open = zero.simd_le(rest).to_bits();
            let (low, high) = (low.to_array(), high.to_array());
            for (lane, row) in (z..=last).take(4).enumerate() {
                if (open >> lane) & 1 == 1 {
                    self.reveal_run(row, low[lane], high[lane], reveal);
                }
            }
            z += 4;
        }
    }

    /// Calls `reveal` with the cells of row `z` from column `low` to `high`, when they are any.
    fn reveal_run(&self, z: i64, low: i64, high: i64, reveal: &mut impl FnMut(Range<usize>)) {
        if low <= high {
            let start = z * i64::from(self.size[0]);
            let cells = |x: i64| usize::try_from(start + x).expect("a cell of the grid");
            reveal(cells(low)..cells(high) + 1);
        }
    }

    /// The center of `cell`, `[x, z]` in halves of a bit, exactly.
    pub(crate) fn center_twice(&self, cell: usize) -> Flat {
        let at = [cell % self.columns(), cell / self.columns()];
        Flat::from_array([0, 1].map(|axis| {
            let index = i128::try_from(at[axis]).expect("a cell of the grid");
            self.center_twice_along(axis, index)
        }))
    }

    /// The center along `axis`, 0 for x and 1 for z, of the cells at `index`, in halves of a bit.
    fn center_twice_along(&self, axis: usize, index: i128) -> i128 {
        halves::of(self.bounds.min()[axis]) + i128::from(self.cell.to_bits()) * (2 * index + 1)
    }

    /// Whether `hit` is true of a cell of the grid whose closed square the segment from `from` to
    /// `to` on the ground plane touches, exactly, corners included, so a segment through a corner
    /// touches the four cells round it; cells are visited column by column, and the first hit
    /// ends the visit. Each column's span of the segment gives the rows it touches, from the
    /// segment's z at the span's ends, a fraction kept whole by its denominator. The z at each
    /// line between columns grows by the same step, so its quotient by the denominator carries
    /// from one column to the next: a segment divides at most four times, however many columns
    /// it crosses.
    pub fn touches(&self, from: Vec3, to: Vec3, mut hit: impl FnMut(usize) -> bool) -> bool {
        let columns = self.columns();
        self.touches_columns(from, to, |column, rows| {
            rows.into_iter().any(|row| hit(row * columns + column))
        })
    }

    /// The cells `touches` visits, a column at a time, in its order: whether `hit` is true of a
    /// column and its run of rows, empty in a column the segment touches no row of.
    pub fn touches_columns(
        &self,
        from: Vec3,
        to: Vec3,
        mut hit: impl FnMut(usize, Range<usize>) -> bool,
    ) -> bool {
        let min = self.bounds.min().map(|axis| i128::from(axis.to_bits()));
        let ground = |position: Vec3| {
            [
                i128::from(position.x.to_bits()) - min[0],
                i128::from(position.z.to_bits()) - min[1],
            ]
        };
        let (mut a, mut b) = (ground(from), ground(to));
        if a[0] > b[0] {
            (a, b) = (b, a);
        }
        let cell = i128::from(self.cell.to_bits());
        let last = |axis: usize| i128::from(self.size[axis]) - 1;
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let first_column = (Rounding::Ceiling.divide(a[0], cell) - 1).max(0);
        let last_column = Rounding::Floor.divide(b[0], cell).min(last(0));
        let index = |at: i128| usize::try_from(at).expect("a cell of the grid");
        let mut rows = |column: i128, low: Quotient, high: Quotient| {
            let first = index(low.ceil().wrapping_sub(1).max(0));
            let end = index(high.floor.min(last(1)).wrapping_add(1).max(0));
            hit(index(column), first..end.max(first))
        };
        if dx == 0 {
            let (low, high) = (a[1].min(b[1]), a[1].max(b[1]));
            let (low, high) = (Quotient::of(low, cell), Quotient::of(high, cell));
            return (first_column..=last_column).any(|column| rows(column, low, high));
        }
        // The segment's z at `x`, times `dx`, over `scale`: a column's span runs from the line
        // before it, or `a`, to the line after it, or `b`. A segment that starts or ends past the
        // grid's columns spans the first or the last column only to that column's line. Within
        // the world's bound each product stays below 2⁹⁵, so the wrapping steps skip the checks
        // a release build makes.
        let scale = dx.wrapping_mul(cell);
        let at = |x: i128| {
            let z = a[1].wrapping_mul(dx);
            Quotient::of(z.wrapping_add(x.wrapping_sub(a[0]).wrapping_mul(dz)), scale)
        };
        let step = Quotient::of(cell.wrapping_mul(dz), scale);
        let mut line = at((first_column + 1) * cell);
        let mut start = at(a[0].max(first_column * cell));
        let end = at(b[0].min((last_column + 1) * cell));
        for column in first_column..=last_column {
            let finish = if column == last_column { end } else { line };
            if rows(column, start.min(finish), start.max(finish)) {
                return true;
            }
            start = line;
            line = line.plus(step, scale);
        }
        false
    }

    /// The cells along `axis`, 0 for x and 1 for z, whose `part` lies within the span from `low`
    /// to `high`, or for a square meets it, both ends in halves of a bit, within the grid's. A
    /// center lies at `2 min + cell (2 i + 1)` halves, and a square from `2 min + 2 cell i` to
    /// the next.
    fn cells_along(
        &self,
        axis: usize,
        low: i128,
        high: i128,
        part: CellExtent,
    ) -> RangeInclusive<i128> {
        let min = halves::of(self.bounds.min()[axis]);
        let cell = i128::from(self.cell.to_bits());
        let (first, end) = match part {
            CellExtent::Center => (
                Rounding::Ceiling.divide(low - min - cell, 2 * cell),
                Self::floor_halves(high - min - cell, 2 * cell),
            ),
            CellExtent::Square => (
                Self::floor_halves(low - min, 2 * cell),
                Self::floor_halves(high - min, 2 * cell),
            ),
        };
        first.max(0)..=end.min(i128::from(self.size[axis]) - 1)
    }

    /// `value / by` rounded down, for halves of a bit within twice the world's bound, which fit
    /// `i64`, whose division is one instruction, where `i128`'s is a library call.
    fn floor_halves(value: i128, by: i128) -> i128 {
        let narrow = |value: i128| i64::try_from(value).expect("halves within the bound fit i64");
        i128::from(narrow(value).div_euclid(narrow(by)))
    }

    /// The index along `axis`, 0 for x and 1 for z, of `at`, which is within the bounds.
    pub(crate) fn index(&self, axis: usize, at: Num) -> usize {
        let offset = at.to_bits() - self.bounds.min()[axis].to_bits();
        let index = (offset / self.cell.to_bits()).min(i64::from(self.size[axis]) - 1);
        usize::try_from(index).expect("a point within the bounds is past their min")
    }
}

/// The part of a cell that a span along an axis must hold, or meet, for the cell to count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CellExtent {
    Center,
    Square,
}

/// Whether a run of `Grid::changed_runs` left the cells or came to them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunChange {
    Lost,
    Gained,
}

/// Whether a cell whose center lies at a disc's reach is in the disc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DiscEdge {
    In,
    Out,
}

impl DiscEdge {
    /// What a square at most the reach's square takes off it: with whole half-bits, a square
    /// below `reach²` is one at most `reach² − 1`.
    const fn cut(self) -> i64 {
        match self {
            Self::In => 0,
            Self::Out => 1,
        }
    }
}

/// The rows a disc may reach on a grid, in halves of a bit: its center from the grid's min, its
/// reach, whether a center at the reach is in it, and the first and last row.
#[derive(Debug, Clone, Copy)]
struct Rows {
    from: [i64; 2],
    reach: i64,
    edge: DiscEdge,
    first: i64,
    last: i64,
}

impl Rows {
    /// Whether every lane of `Grid::rows_in_lanes` stays in its domain on cells of `cell` bits: a
    /// row past the last of a step lies at most 7 cells beyond the reach, so each offset fits an
    /// `i32` and each square 62 bits.
    const fn fit_lanes(&self, cell: i64) -> bool {
        self.reach + 8 * cell < 1 << 31
    }
}

/// A row's run of cells, from column `first` to `end`, both in.
#[derive(Debug, Clone, Copy)]
struct Run {
    first: i128,
    end: i128,
}

impl Run {
    /// The run of the columns from `low` to `high` that `hits` holds of, one run as a convex
    /// shape's row is; `None` when it holds of none. Each boundary is searched from `near`'s, the
    /// run of the row before, as a convex shape's boundaries move little from row to row: a
    /// boundary that is still hit steps out until the first miss, and one that is missed steps in
    /// until the first hit, so the cells between them take no test. A row whose run shares no
    /// cell with `near`'s is searched from `low`.
    fn of_row(
        low: i128,
        high: i128,
        near: Option<Self>,
        hits: impl Fn(i128) -> bool,
    ) -> Option<Self> {
        let first = near
            .and_then(|near| {
                let (first, end) = (near.first.clamp(low, high), near.end.clamp(low, high));
                if hits(first) {
                    Some(
                        (low..first)
                            .rev()
                            .take_while(|&column| hits(column))
                            .last()
                            .unwrap_or(first),
                    )
                } else {
                    (first + 1..=end).find(|&column| hits(column))
                }
            })
            .or_else(|| (low..=high).find(|&column| hits(column)))?;
        let from = near.map_or(first, |near| near.end.clamp(first, high));
        let end = if from == first || hits(from) {
            (from + 1..=high)
                .take_while(|&column| hits(column))
                .last()
                .unwrap_or(from)
        } else {
            (first..from)
                .rev()
                .find(|&column| hits(column))
                .expect("the first is hit")
        };
        Some(Self { first, end })
    }
}

/// A value over a positive divisor: the floor of their quotient, and what remains, from 0 to
/// below the divisor, so two values over one divisor order as their quotients do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Quotient {
    floor: i128,
    rest: i128,
}

impl Quotient {
    /// `value` over `by`, which is positive. A segment's values within the world's bound stay
    /// below 2¹⁰⁰, and every floor and rest within them, so the wrapping steps here skip the
    /// checks a release build makes.
    fn of(value: i128, by: i128) -> Self {
        // The floor of a positive divisor's quotient, as `div_euclid` gives it: `Rounding`'s
        // division takes one native division for magnitudes within 64 bits, where `i128`'s is a
        // library call.
        let floor = Rounding::Floor.divide(value, by);
        Self {
            floor,
            rest: value.wrapping_sub(floor.wrapping_mul(by)),
        }
    }

    /// The quotient rounded up.
    const fn ceil(self) -> i128 {
        self.floor.wrapping_add((self.rest != 0) as i128)
    }

    /// The sum of the values of `self` and `other`, over the same `by`.
    const fn plus(self, other: Self, by: i128) -> Self {
        let rest = self.rest.wrapping_add(other.rest);
        let carry = rest >= by;
        Self {
            floor: self
                .floor
                .wrapping_add(other.floor)
                .wrapping_add(carry as i128),
            rest: if carry { rest.wrapping_sub(by) } else { rest },
        }
    }
}

#[cfg(test)]
mod tests;
