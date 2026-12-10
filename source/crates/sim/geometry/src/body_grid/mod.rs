use std::ops::{ControlFlow, RangeInclusive};

use campfire_math::{Num, Rounding, Vec3};

use crate::cell_key::CellKey;
use crate::cell_levels::CellLevels;
use crate::placed::Placed;
use crate::row_index::{RowEntries, RowIndex};

#[cfg(feature = "internals")]
pub(crate) mod bench;

/// The bodies of a stage, as a sorted index of cells of the ground plane in levels by size: a
/// body sits in the cell of its center at the least level whose cell is twice its bound, the
/// radius of the least circle that holds it, and a query of a box visits, at each level that
/// holds a body, the bodies of the cells it covers grown by that level's widest bound, so it meets
/// every body that may reach into the box, each once, and few others; a wide body makes only its
/// own level's cells wide. The base cell is the power of two of raw units at or below twice the
/// narrowest bound, a meter at least, so a cell's row and column are a shift, where a division
/// was a quarter of a search of a walker's reach. A sort,
/// not a grid over the map, as a map may be wide and its bodies few, as the broadphase finds its
/// pairs. Its buffers stay between builds, so a build allocates nothing once they have grown, and
/// costs `n log n`; a query finds the bodies of each row of cells it covers from where each row
/// starts, searches only those, and never costs more than a pass over each level's bodies. A level
/// whose rows spread far wider than its bodies keeps no row starts, and a query searches all its
/// bodies for each row.
#[derive(Debug)]
pub struct BodyGrid<K, I> {
    levels: CellLevels,
    /// Each level that holds a body, in order, with its widest bound.
    widest: Vec<LevelWidest>,
    /// Sorted by level, row, column, then id, and where each level's rows start.
    entries: Vec<Indexed<K, I>>,
    /// Each entry's cell, beside it: a search runs over these dense keys, not over the bodies.
    cells: Vec<CellKey>,
    rows: RowIndex<u8>,
    /// The bodies of a build and their order, kept between builds.
    placed: Vec<Indexed<K, I>>,
    order: Vec<Order>,
}

/// A level that holds a body, and the widest bound of its bodies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LevelWidest {
    level: u8,
    widest: Num,
}

/// A body to index: its unit's id, whose number orders it, the key its reader finds the unit by,
/// and the body where it
/// stands, a point for a unit with no body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Indexed<K, I> {
    pub id: I,
    pub key: K,
    pub body: Placed,
}

/// A body's place in a build's order: its cell's key above its id's number, so a sort compares one
/// number, and where it lies among the bodies placed. A sort of these moves 32 bytes an entry,
/// where one of the bodies moves each whole body. Every cell is of layer 0.
#[derive(Debug, Clone, Copy)]
struct Order {
    key: u128,
    placed: u32,
}

impl Order {
    /// The cell of its key, the high half.
    const fn cell(self) -> CellKey {
        CellKey::from_bits((self.key >> 64) as u64)
    }
}

impl<K, I> Default for BodyGrid<K, I> {
    fn default() -> Self {
        Self {
            levels: CellLevels::new(Num::ONE),
            widest: Vec::new(),
            entries: Vec::new(),
            cells: Vec::new(),
            rows: RowIndex::default(),
            placed: Vec::new(),
            order: Vec::new(),
        }
    }
}

impl<K: Copy, I: Copy + Into<u64>> BodyGrid<K, I> {
    /// Indexes `bodies` in place of what it held.
    pub fn rebuild(&mut self, bodies: impl IntoIterator<Item = Indexed<K, I>>) {
        self.placed.clear();
        self.placed.extend(bodies);
        self.index_placed();
    }

    /// Indexes the bodies `placed` holds; inlined, as `rebuild` runs 1.9 % slower with a call.
    #[inline(always)]
    fn index_placed(&mut self) {
        let narrowest = self
            .placed
            .iter()
            .map(|entry| entry.body.shape.bound())
            .min();
        let side = narrowest
            .unwrap_or(Num::ZERO)
            .checked_mul_int(2)
            .expect("a body's bound is within 2,048 m");
        let side = side.max(Num::ONE).to_bits();
        self.levels = CellLevels::new(Num::from_bits(1 << side.ilog2()));
        let levels = self.levels;
        self.order.clear();
        self.order
            .extend(self.placed.iter().enumerate().map(|(placed, entry)| {
                let at = entry.body.position;
                let level = levels.level(entry.body.shape.bound());
                let cells = LevelCells::of(levels, level, Num::ZERO);
                let (row, column) = (cells.index(at.z.to_bits()), cells.index(at.x.to_bits()));
                let cell = CellKey::new(0, level, row, column);
                Order {
                    key: (u128::from(cell.to_bits()) << 64) | u128::from(entry.id.into()),
                    placed: u32::try_from(placed).expect("bodies fit u32"),
                }
            }));
        self.order.sort_unstable_by_key(|order| order.key);
        let placed = &self.placed;
        self.entries.clear();
        self.entries
            .extend(self.order.iter().map(|order| placed[order.placed as usize]));
        self.cells.clear();
        self.cells
            .extend(self.order.iter().map(|order| order.cell()));
        self.widest.clear();
        for (entry, &cell) in self.entries.iter().zip(&self.cells) {
            let (level, bound) = (cell.level(), entry.body.shape.bound());
            match self.widest.last_mut() {
                Some(last) if last.level == level => last.widest = last.widest.max(bound),
                _ => self.widest.push(LevelWidest {
                    level,
                    widest: bound,
                }),
            }
        }
        let rows = self.cells.iter().map(|cell| (cell.level(), cell.row()));
        self.rows.rebuild(rows);
    }

    /// How many bodies it holds.
    pub const fn len(&self) -> usize {
        self.entries.len()
    }

    pub const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Calls `visit` with each body whose bound's disc may reach into the box of the ground plane
    /// from `low` to `high`, `[x, z]` each, each body once, in no order a caller may rely on, until
    /// it breaks.
    pub fn visit(
        &self,
        low: [Num; 2],
        high: [Num; 2],
        visit: impl FnMut(&Indexed<K, I>) -> ControlFlow<()>,
    ) {
        let spans = BoxSpans {
            low: low.map(Num::to_bits),
            high: high.map(Num::to_bits),
        };
        let _ = self.visit_spans(&spans, visit);
    }

    /// Calls `visit` with each body whose bound's disc may come within `reach` of `position` on the
    /// ground plane, as `visit` does.
    pub fn visit_near(
        &self,
        position: Vec3,
        reach: Num,
        visit: impl FnMut(&Indexed<K, I>) -> ControlFlow<()>,
    ) {
        let low = [position.x, position.z].map(|axis| axis.checked_sub(reach).unwrap_or(Num::MIN));
        let high = [position.x, position.z].map(|axis| axis.checked_add(reach).unwrap_or(Num::MAX));
        self.visit(low, high, visit);
    }

    /// Calls `visit` with each body whose bound's disc may come within `reach` of the segment
    /// from `from` to `to` on the ground plane, each body once, in no order a caller may rely on,
    /// until it breaks; what it cost. It searches, in each row of cells the segment grown by
    /// `reach` crosses, only the columns the part of the segment near that row spans, so a line
    /// across the stage costs by its length, where the box round it holds every body.
    pub fn visit_along(
        &self,
        from: Vec3,
        to: Vec3,
        reach: Num,
        visit: impl FnMut(&Indexed<K, I>) -> ControlFlow<()>,
    ) -> Visited {
        let ends = [from, to].map(|end| [end.x.to_bits(), end.z.to_bits()]);
        let reach = reach.to_bits().max(0);
        // An end or a reach no place of a world is near would carry the spans' sums past a
        // number: the search is then of every body, which is all such a segment may promise.
        let wide = |bits: &i64| bits.unsigned_abs() >= LineSpans::WIDE.unsigned_abs();
        if wide(&reach) || ends.iter().flatten().any(wide) {
            let all = BoxSpans {
                low: [i64::MIN; 2],
                high: [i64::MAX; 2],
            };
            return self.visit_spans(&all, visit);
        }
        // From the end of the lower `z`, so a row's part of the segment is found by one sign.
        let [low, high] = if ends[0][1] <= ends[1][1] {
            ends
        } else {
            [ends[1], ends[0]]
        };
        self.visit_spans(&LineSpans { low, high, reach }, visit)
    }

    /// Calls `visit` with each body of the cells `spans` covers at its level, each once, until
    /// it breaks; what it cost.
    fn visit_spans<S: Spans>(
        &self,
        spans: &S,
        mut visit: impl FnMut(&Indexed<K, I>) -> ControlFlow<()>,
    ) -> Visited {
        let mut cost = Visited::default();
        for (rows, &LevelWidest { level, widest }) in self.rows.layers().zip(&self.widest) {
            debug_assert_eq!(rows.layer(), level);
            let at = LevelCells::of(self.levels, level, widest);
            let covered = spans.rows(at);
            let run = rows.entries();
            // A span over more rows than the level has bodies costs less as one pass over them.
            let row_count = covered.end().abs_diff(*covered.start()).saturating_add(1);
            if row_count > run.len() as u64 {
                cost.rows = cost.rows.saturating_add(Visited::count(run.len()));
                let bodies = self.entries[run.clone()].iter().zip(&self.cells[run]);
                for (body, &cell) in bodies {
                    let inside = covered.contains(&cell.row())
                        && spans.columns(at, cell.row()).contains(&cell.column());
                    if !inside {
                        continue;
                    }
                    cost.bodies = cost.bodies.saturating_add(1);
                    if visit(body).is_break() {
                        cost.broke = true;
                        return cost;
                    }
                }
                continue;
            }
            for row in *covered.start().max(&rows.first())..=*covered.end().min(&rows.last()) {
                let Some(found) = rows.row(row) else {
                    continue;
                };
                cost.rows = cost.rows.saturating_add(1);
                let (RowEntries::Row(run) | RowEntries::Layer(run)) = found;
                let cells = &self.cells[run.clone()];
                let columns = spans.columns(at, row);
                let (first, last) = (
                    CellKey::clamped(0, level, row, *columns.start()),
                    CellKey::clamped(0, level, row, *columns.end()),
                );
                let start = cells.partition_point(|&cell| cell < first);
                let end = start + cells[start..].partition_point(|&cell| cell <= last);
                for body in &self.entries[run.start + start..run.start + end] {
                    cost.bodies = cost.bodies.saturating_add(1);
                    if visit(body).is_break() {
                        cost.broke = true;
                        return cost;
                    }
                }
            }
        }
        cost
    }
}

/// What a visit cost: the rows of cells it searched, or the bodies of a level it passed over in
/// place of its rows, fewer than them, and the bodies it called `visit` with; and whether the
/// visit broke.
#[must_use]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Visited {
    pub broke: bool,
    pub rows: u32,
    pub bodies: u32,
}

impl Visited {
    /// `count` as a cost, the most a cost holds for more.
    fn count(count: usize) -> u32 {
        u32::try_from(count).unwrap_or(u32::MAX)
    }
}

/// A level's cells as a search sees them: the power of two their side is, in raw units, and the
/// widest bound of its bodies, by which a search grows, in raw units.
#[derive(Debug, Clone, Copy)]
struct LevelCells {
    shift: u32,
    grow: i64,
}

impl LevelCells {
    /// The cells of `level` of `levels`, whose base is a power of two, with bodies as wide as
    /// `widest`.
    const fn of(levels: CellLevels, level: u8, widest: Num) -> Self {
        let cell = levels.cell(level);
        debug_assert!(cell.unsigned_abs().is_power_of_two());
        Self {
            shift: cell.trailing_zeros(),
            grow: widest.to_bits(),
        }
    }

    /// The side of a cell.
    const fn cell(self) -> i64 {
        1 << self.shift
    }

    /// The row or column that holds `bits` along its axis: the floor of its division by a cell.
    const fn index(self, bits: i64) -> i64 {
        bits >> self.shift
    }
}

/// What a search covers of a level: its rows, and the columns of each.
trait Spans {
    fn rows(&self, at: LevelCells) -> RangeInclusive<i64>;

    fn columns(&self, at: LevelCells, row: i64) -> RangeInclusive<i64>;
}

/// A box of the ground plane, from `low` to `high`, `[x, z]` each, in raw units: the same columns
/// in each of its rows.
#[derive(Debug, Clone, Copy)]
struct BoxSpans {
    low: [i64; 2],
    high: [i64; 2],
}

impl BoxSpans {
    const fn span(&self, at: LevelCells, axis: usize) -> RangeInclusive<i64> {
        let from = at.index(self.low[axis].saturating_sub(at.grow));
        from..=at.index(self.high[axis].saturating_add(at.grow))
    }
}

impl Spans for BoxSpans {
    fn rows(&self, at: LevelCells) -> RangeInclusive<i64> {
        self.span(at, 1)
    }

    fn columns(&self, at: LevelCells, _: i64) -> RangeInclusive<i64> {
        self.span(at, 0)
    }
}

/// A segment of the ground plane from `low` to `high`, `[x, z]` each, in raw units, `low` of the
/// lower `z`, and how near it a body's disc counts: each below `WIDE`, so its sums fit a number.
#[derive(Debug, Clone, Copy)]
struct LineSpans {
    low: [i64; 2],
    high: [i64; 2],
    reach: i64,
}

impl LineSpans {
    /// The bound of an end and of a reach: 2³⁶ m, 2¹⁶ times the world's. A gap is then below
    /// 2⁶¹, with the widest bound a body has, and an end a gap and a cell off below 2⁶².
    const WIDE: i64 = 1 << 60;

    /// How far from the segment a center of the level's bodies may lie: the reach and the widest
    /// bound.
    const fn gap(&self, at: LevelCells) -> i64 {
        self.reach + at.grow
    }
}

impl Spans for LineSpans {
    fn rows(&self, at: LevelCells) -> RangeInclusive<i64> {
        let gap = self.gap(at);
        at.index(self.low[1] - gap)..=at.index(self.high[1] + gap)
    }

    /// The columns of the centers within the gap of the part of the segment whose `z` lies
    /// within the gap of `row`, one of its rows: a center of the row nearer the segment than the
    /// gap is that near a point of this part, whose `x` lies between its ends', each rounded
    /// outward.
    fn columns(&self, at: LevelCells, row: i64) -> RangeInclusive<i64> {
        let gap = self.gap(at);
        let ([x, z], [to_x, to_z]) = (self.low, self.high);
        let (run, rise) = (to_x - x, to_z - z);
        // The part's ends along `z`, from the segment's lower end.
        let from = (row * at.cell() - gap).max(z) - z;
        let to = ((row + 1) * at.cell() + gap).min(to_z) - z;
        // How far along `x` the segment is `part` along `z`. A part that ends at an end of the
        // segment, as each does of a segment within one row's reach, takes no division; the
        // product of another may pass a number, and its quotient lies within the run.
        let along = |part: i64, rounding: Rounding| {
            if part == 0 {
                0
            } else if part == rise {
                run
            } else {
                let product = i128::from(part) * i128::from(run);
                i64::try_from(rounding.divide(product, i128::from(rise)))
                    .expect("a part of the run lies within it")
            }
        };
        let (low, high) = if rise == 0 {
            (x.min(to_x), x.max(to_x))
        } else {
            let (near, far) = if run >= 0 { (from, to) } else { (to, from) };
            (
                x + along(near, Rounding::Floor),
                x + along(far, Rounding::Ceiling),
            )
        };
        at.index(low - gap)..=at.index(high + gap)
    }
}

impl<K: Copy + PartialEq, I: Copy + PartialEq + Into<u64>> BodyGrid<K, I> {
    /// Indexes `bodies` in place of what it held, as `rebuild` does, but keeps the index as it is
    /// when they are the bodies it holds, in the same order: for a caller whose bodies often stand
    /// still between two builds, as a read that no move came before.
    pub fn refresh(&mut self, bodies: impl IntoIterator<Item = Indexed<K, I>>) {
        let mut bodies = bodies.into_iter();
        let mut held = 0;
        let differs = bodies.find(|body| {
            let same = self.placed.get(held) == Some(body);
            held += usize::from(same);
            !same
        });
        if differs.is_none() && held == self.placed.len() {
            return;
        }
        self.placed.truncate(held);
        self.placed.extend(differs);
        self.placed.extend(bodies);
        self.index_placed();
    }
}

#[cfg(test)]
mod tests;
