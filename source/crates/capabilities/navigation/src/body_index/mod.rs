use std::cmp::Ordering;
use std::mem;
use std::ops::{ControlFlow, Range};

use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_declarations::Cache;
use campfire_geometry::{CellLevels, Grid, MAX_BOUND, Placed, RowEntries, RowIndex, Shape};
use campfire_math::{Distance, Num, Vec3};
use campfire_sim::StableId;
use campfire_units::{Body, Layer};

use crate::segment::Segment;
use crate::walker::Walker;

#[cfg(feature = "internals")]
pub(crate) mod bench;

/// Bodies that stand, by layer and by the square buckets their bounding boxes cover, so a query
/// sees only the bodies of its layer. As a resource it holds the
/// static bodies, those of the living units that cannot walk: collision finds a walker's static
/// contacts in it, and the pathing grid the static bodies near one that changed. Steering keeps
/// another for the units that stand this tick. Buckets come in levels by size, the base twice the
/// widest walker's radius wide, so a walker's box covers at most four of it; a body goes into the
/// least level whose buckets are twice its box's half extents, so it covers at most four of
/// them, and a wide structure does not cover thousands of a walker's. Any base finds the same
/// bodies. Derived from the bodies, not state: each change of them changes only the buckets of
/// the bodies it touched.
#[derive(Resource, Debug)]
pub(crate) struct BodyIndex {
    levels: CellLevels,
    /// The bodies, by stable id.
    bodies: Vec<IndexedBody>,
    /// Each body once in each bucket its box covers at its level, sorted, and where each row of
    /// buckets starts.
    entries: Vec<Entry>,
    rows: RowIndex<LayerLevel>,
    /// The bodies the last update took away, and those it put in, by stable id: a body that
    /// changed is in both.
    removed: Vec<IndexedBody>,
    added: Vec<IndexedBody>,
    /// The new bodies' entries, and the entries they merge into, kept between updates.
    fresh: Vec<Entry>,
    merged: Vec<Entry>,
    /// Whether an update filled it: a new index's first is no change of the bodies, which stood
    /// there before it, as after a restore.
    filled: bool,
}

/// A unit's body as an index of bodies that stand sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexedBody {
    pub id: StableId,
    pub position: Vec3,
    pub shape: Shape,
    pub layer: Layer,
}

/// A layer, and a level of buckets in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LayerLevel {
    layer: Layer,
    level: u8,
}

/// A body in one bucket of its layer and level, and whether the bucket is in the first row and
/// the first column of the body's buckets. Entries order by their bucket, then their body's
/// stable id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Entry {
    bucket: BucketKey,
    body: IndexedBody,
    first_row: bool,
    first_column: bool,
}

/// A bucket of a layer's level, packed so that buckets order as their layer, level, row and
/// column do: the layer in the top byte, the level in the next 6 bits, the row offset into the
/// next 50, the column offset into the low 64, so a search compares one number, not four.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct BucketKey(u128);

/// A square of the ground plane a search covers, from `low` to `high`, `[x, z]` each, in raw
/// units, both in.
#[derive(Debug, Clone, Copy)]
struct Square {
    low: [i64; 2],
    high: [i64; 2],
}

/// The buckets a box covers along one axis, `low` to `high`, both in.
#[derive(Debug, Clone, Copy)]
struct Buckets {
    low: i64,
    high: i64,
}

impl Entry {
    /// Its place in the order of entries.
    const fn order(&self) -> (BucketKey, StableId) {
        (self.bucket, self.body.id)
    }
}

impl BucketKey {
    /// The rows that fit, from −2⁴⁹ to 2⁴⁹ − 1. A body's rows lie within ±2⁴⁵, as positions lie
    /// within ±2⁴⁴ bits, a radius within 2,048 m, and a bucket is at least 2 bits wide; a search's
    /// rows past them clamp to the ends, whose buckets hold no body.
    const ROWS: i64 = 1 << 49;
    /// The levels that fit: a base of 2 bits doubled 35 times passes twice 2,048 m, 2³⁶ bits.
    const LEVELS: u8 = 1 << 6;

    /// Its layer, level and row.
    const fn layer_row(self) -> (LayerLevel, i64) {
        let high = (self.0 >> 64) as u64;
        let row = (high & ((1 << 50) - 1)).cast_signed() - Self::ROWS;
        let at = LayerLevel {
            layer: Layer::new((high >> 56) as u8),
            level: ((high >> 50) & 0x3f) as u8,
        };
        (at, row)
    }

    const fn new(at: LayerLevel, row: i64, column: i64) -> Self {
        debug_assert!(at.level < Self::LEVELS);
        let row = if row < -Self::ROWS {
            0
        } else if row >= Self::ROWS {
            2 * Self::ROWS - 1
        } else {
            row + Self::ROWS
        };
        let high =
            ((at.layer.get() as u64) << 56) | ((at.level as u64) << 50) | row.cast_unsigned();
        let low = column.cast_unsigned() ^ (1 << 63);
        Self(((high as u128) << 64) | low as u128)
    }
}

impl IndexedBody {
    /// The body `body` of unit `id`, standing at `position`.
    pub const fn of(id: StableId, position: Vec3, body: &Body) -> Self {
        Self {
            id,
            position,
            shape: body.shape(),
            layer: body.layer(),
        }
    }

    /// Whether `segment` comes closer than `reach` to the body: a walker of that radius along
    /// it would overlap it. Touching is not closer.
    pub(crate) fn comes_closer(&self, segment: Segment, reach: Distance) -> bool {
        Placed::new(self.position, self.shape).comes_closer(segment.start(), segment.end(), reach)
    }

    /// Whether the insides of the body and of `other` share a point: touching is not overlap.
    pub(crate) fn overlaps(&self, other: Placed) -> bool {
        Placed::new(self.position, self.shape).overlaps(other)
    }

    /// Calls `mark` with each row's run of the cells of `grid` whose centers come closer than
    /// `reach` to the body, as a walker of that radius may not stand in them. Rows in order.
    pub(crate) fn spans_closer(&self, grid: &Grid, reach: Num, mark: impl FnMut(Range<usize>)) {
        match &self.shape {
            Shape::Circle(radius) => grid.spans_closer(self.position, reach + radius.get(), mark),
            Shape::Box(body) => grid.box_spans_closer(self.position, body, reach, mark),
        }
    }
}

impl BodyIndex {
    /// An empty index for walkers at most `widest` in radius, 0 when none has a body.
    pub(crate) fn new(widest: Num) -> Self {
        // With no walker of a body any width serves, and a bucket of 0 divides by 0.
        let widest = if widest > Num::ZERO {
            widest
        } else {
            MAX_BOUND
        };
        Self::of_levels(CellLevels::new(widest + widest))
    }

    /// An empty index with the same buckets.
    pub(crate) fn sibling(&self) -> Self {
        Self::of_levels(self.levels)
    }

    fn of_levels(levels: CellLevels) -> Self {
        Self {
            levels,
            bodies: Vec::new(),
            entries: Vec::new(),
            rows: RowIndex::default(),
            removed: Vec::new(),
            added: Vec::new(),
            fresh: Vec::new(),
            merged: Vec::new(),
            filled: false,
        }
    }

    /// Makes `bodies`, sorted by stable id, the index's bodies; whether they changed. The
    /// bodies the change took away and put in stay for `removed` and `added`.
    pub(crate) fn update(&mut self, bodies: &[IndexedBody]) -> bool {
        debug_assert!(bodies.is_sorted_by_key(|body| body.id));
        self.filled = true;
        self.removed.clear();
        self.added.clear();
        if self.bodies == bodies {
            return false;
        }
        let (mut old, mut new) = (0, 0);
        loop {
            match (self.bodies.get(old), bodies.get(new)) {
                (Some(&was), Some(&is)) => match was.id.cmp(&is.id) {
                    Ordering::Less => {
                        self.removed.push(was);
                        old += 1;
                    }
                    Ordering::Greater => {
                        self.added.push(is);
                        new += 1;
                    }
                    Ordering::Equal => {
                        if was != is {
                            self.removed.push(was);
                            self.added.push(is);
                        }
                        old += 1;
                        new += 1;
                    }
                },
                (Some(&was), None) => {
                    self.removed.push(was);
                    old += 1;
                }
                (None, Some(&is)) => {
                    self.added.push(is);
                    new += 1;
                }
                (None, None) => break,
            }
        }
        let removed = &self.removed;
        self.entries.retain(|entry| {
            removed
                .binary_search_by_key(&entry.body.id, |body| body.id)
                .is_err()
        });
        self.fresh.clear();
        for body in &self.added {
            let extent = body.shape.extent();
            let at = LayerLevel {
                layer: body.layer,
                level: self.levels.level(extent[0].max(extent[1])),
            };
            let cell = self.levels.cell(at.level);
            let rows = Buckets::covering(cell, body.position.z, extent[1]);
            let columns = Buckets::covering(cell, body.position.x, extent[0]);
            for row in rows.low..=rows.high {
                debug_assert!(row.abs() < BucketKey::ROWS, "a body's rows fit a key");
                self.fresh
                    .extend((columns.low..=columns.high).map(|column| Entry {
                        bucket: BucketKey::new(at, row, column),
                        body: *body,
                        first_row: row == rows.low,
                        first_column: column == columns.low,
                    }));
            }
        }
        self.fresh.sort_unstable_by_key(Entry::order);
        self.merged.clear();
        self.merged
            .reserve_exact(self.entries.len() + self.fresh.len());
        let (mut kept, mut put) = (0, 0);
        while kept < self.entries.len() && put < self.fresh.len() {
            if self.entries[kept].order() < self.fresh[put].order() {
                self.merged.push(self.entries[kept]);
                kept += 1;
            } else {
                self.merged.push(self.fresh[put]);
                put += 1;
            }
        }
        self.merged.extend_from_slice(&self.entries[kept..]);
        self.merged.extend_from_slice(&self.fresh[put..]);
        mem::swap(&mut self.entries, &mut self.merged);
        let rows = self.entries.iter().map(|entry| entry.bucket.layer_row());
        self.rows.rebuild(rows);
        self.bodies.clear();
        self.bodies.extend_from_slice(bodies);
        true
    }

    /// Whether an update filled it.
    pub(crate) const fn is_filled(&self) -> bool {
        self.filled
    }

    pub(crate) const fn removed(&self) -> &[IndexedBody] {
        self.removed.as_slice()
    }

    pub(crate) const fn added(&self) -> &[IndexedBody] {
        self.added.as_slice()
    }

    /// How many static bodies the index holds.
    pub(crate) const fn len(&self) -> usize {
        self.bodies.len()
    }

    /// Calls `visit` once with each body of `layer` whose bounding box meets the square `reach`
    /// from `point` on each side, on the ground plane: every body of the layer that comes within
    /// `reach` of `point`, and some that do not. In order of the buckets, row by row.
    pub(crate) fn near(
        &self,
        layer: Layer,
        point: Vec3,
        reach: Num,
        mut visit: impl FnMut(&IndexedBody),
    ) {
        let all = self.meeting(layer, Square::around(point, reach), |body| {
            visit(body);
            ControlFlow::Continue(())
        });
        debug_assert!(
            all.is_continue(),
            "a visit that never breaks meets every body"
        );
    }

    /// Whether `hit` holds of a body of `layer` whose bounding box meets the square `reach` from
    /// `point` on each side, as `near` visits them, stopping at the first.
    pub(crate) fn any_near(
        &self,
        layer: Layer,
        point: Vec3,
        reach: Num,
        mut hit: impl FnMut(&IndexedBody) -> bool,
    ) -> bool {
        let met = self.meeting(layer, Square::around(point, reach), |body| {
            if hit(body) {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        });
        met.is_break()
    }

    /// Whether a body of `walker`'s layer comes closer to `segment` than the walker's radius,
    /// exactly: whether the walker along it would overlap one.
    pub(crate) fn blocks(&self, segment: Segment, walker: Walker) -> bool {
        self.blocks_where(segment, walker, |_| true)
    }

    /// Whether a body that `counts` blocks `walker` along `segment`, as `blocks` says of every
    /// body.
    pub(crate) fn blocks_where(
        &self,
        segment: Segment,
        walker: Walker,
        counts: impl Fn(&IndexedBody) -> bool,
    ) -> bool {
        // A walker of a negative radius comes closer to nothing.
        let Some(reach) = Distance::new(walker.radius) else {
            return false;
        };
        let radius = walker.radius;
        let (from, to) = (segment.start(), segment.end());
        let span = |a: Num, b: Num| [(a.min(b) - radius).to_bits(), (a.max(b) + radius).to_bits()];
        let ([low_x, high_x], [low_z, high_z]) = (span(from.x, to.x), span(from.z, to.z));
        let square = Square {
            low: [low_x, low_z],
            high: [high_x, high_z],
        };
        let met = self.meeting(walker.layer, square, |body| {
            if counts(body) && body.comes_closer(segment, reach) {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        });
        met.is_break()
    }

    /// Whether a body the last update put in blocks `walker` along `segment`, as `blocks` says:
    /// a test of those bodies alone, which are few.
    pub(crate) fn added_blocks(&self, segment: Segment, walker: Walker) -> bool {
        Distance::new(walker.radius).is_some_and(|reach| {
            (self.added.iter())
                .any(|body| body.layer == walker.layer && body.comes_closer(segment, reach))
        })
    }

    /// Calls `visit` once with each body of `layer` in the buckets `square` covers at the body's
    /// level, in the first of them its own buckets share, until it breaks: that bucket is in the
    /// first row of the search's or of the body's buckets, and in the first column of either.
    /// Level by level, then row by row.
    fn meeting(
        &self,
        layer: Layer,
        square: Square,
        mut visit: impl FnMut(&IndexedBody) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        for rows in self
            .rows
            .layers()
            .filter(|rows| rows.layer().layer == layer)
        {
            let at = rows.layer();
            let cell = self.levels.cell(at.level);
            let span = |axis: usize| Buckets {
                low: square.low[axis].div_euclid(cell),
                high: square.high[axis].div_euclid(cell),
            };
            let (columns, covered) = (span(0), span(1));
            for row in covered.low.max(rows.first())..=covered.high.min(rows.last()) {
                let Some(found) = rows.row(row) else {
                    continue;
                };
                let (RowEntries::Row(entries) | RowEntries::Layer(entries)) = found;
                let entries = &self.entries[entries];
                let (low, high) = (
                    BucketKey::new(at, row, columns.low),
                    BucketKey::new(at, row, columns.high),
                );
                let start = entries.partition_point(|entry| entry.bucket < low);
                let run = entries[start..]
                    .iter()
                    .take_while(|entry| entry.bucket <= high);
                for entry in run {
                    let first = (row == covered.low || entry.first_row)
                        && (entry.bucket == low || entry.first_column);
                    if first {
                        visit(&entry.body)?;
                    }
                }
            }
        }
        ControlFlow::Continue(())
    }
}

impl Square {
    /// The square `reach` from `point` on each side.
    const fn around(point: Vec3, reach: Num) -> Self {
        let (x, z, reach) = (point.x.to_bits(), point.z.to_bits(), reach.to_bits());
        Self {
            low: [x - reach, z - reach],
            high: [x + reach, z + reach],
        }
    }
}

impl Buckets {
    /// The buckets of width `cell`, in raw units, that cover `center` less `reach` to `center`
    /// plus `reach`.
    const fn covering(cell: i64, center: Num, reach: Num) -> Self {
        let (center, reach) = (center.to_bits(), reach.to_bits());
        Self {
            low: (center - reach).div_euclid(cell),
            high: (center + reach).div_euclid(cell),
        }
    }
}

/// Over the world's whole bound.
impl Cache for BodyIndex {
    fn installed(_: &World) -> Option<Self> {
        Some(Self::new(MAX_BOUND))
    }

    /// As the install or the map's load put it in, its buckets kept.
    fn clear(&mut self) {
        *self = self.sibling();
    }
}

#[cfg(test)]
mod tests;
