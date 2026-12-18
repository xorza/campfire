use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use campfire_common::DeclaredName;
use campfire_geometry::Bounds;
use campfire_math::Num;
use campfire_navigation::WallData;
use campfire_units::MapPoint;

use crate::zero_hour::looks::axes::cell_frame::CellFrame;

/// A map's cliffs and water as the pathfinder blocks the ground with them (09-zero-hour.md,
/// Cliffs are walls; 09-zero-hour.md, Water is a surface): each cliff cell of the game's, and each
/// cell of the eight round one, as `Pathfinder::classifyMapCell` grows them, but those under water,
/// which stay water as the game's growth turns only a clear cell; and each water cell apart, which
/// grows none; each merged row by row into rectangles of whole cells, each a run of one row's cells
/// and the same run of the rows after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GroundWalls {
    cliffs: Vec<CellRect>,
    water: Vec<CellRect>,
}

/// A rectangle of the game's cells, its columns and its rows, both ends in.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CellRect {
    columns: RangeInclusive<usize>,
    rows: RangeInclusive<usize>,
}

impl GroundWalls {
    /// The walls of `cliffs` and `water`, a cell each, the game's row after row of `columns`
    /// cells.
    pub(crate) fn of(cliffs: &[bool], water: &[bool], columns: usize) -> Self {
        debug_assert!(columns > 0 && cliffs.len().is_multiple_of(columns));
        debug_assert_eq!(cliffs.len(), water.len(), "a cell of each");
        let rows = cliffs.len() / columns;
        let grown: Vec<bool> = (0..cliffs.len())
            .map(|at| {
                let (column, row) = (at % columns, at / columns);
                let near = |at: usize, len: usize| at.saturating_sub(1)..=(at + 1).min(len - 1);
                !water[at]
                    && near(row, rows).any(|row| {
                        near(column, columns).any(|column| cliffs[row * columns + column])
                    })
            })
            .collect();
        Self {
            cliffs: Self::rects(&grown, columns),
            water: Self::rects(water, columns),
        }
    }

    /// The rectangles of `cells`, row after row of `columns` cells, by their first row, then their
    /// first column.
    fn rects(cells: &[bool], columns: usize) -> Vec<CellRect> {
        let rows = cells.len() / columns;
        // Each open rectangle by its run of columns, the rows it holds so far.
        let mut open: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        let mut rects = Vec::new();
        for (row, cells) in cells.chunks_exact(columns).enumerate() {
            let mut runs = Vec::new();
            let mut at = 0;
            while at < columns {
                if cells[at] {
                    let start = at;
                    while at < columns && cells[at] {
                        at += 1;
                    }
                    runs.push((start, at - 1));
                } else {
                    at += 1;
                }
            }
            let mut held = BTreeMap::new();
            for run in runs {
                held.insert(run, open.remove(&run).unwrap_or(row));
            }
            rects.extend(open.into_iter().map(|((first, last), from)| CellRect {
                columns: first..=last,
                rows: from..=row - 1,
            }));
            open = held;
        }
        rects.extend(open.into_iter().map(|((first, last), from)| CellRect {
            columns: first..=last,
            rows: from..=rows - 1,
        }));
        rects.sort_by_key(|rect| (*rect.rows.start(), *rect.columns.start()));
        rects
    }

    /// Each rectangle as a wall on the engine's axes, its cells placed by `frame`, cut to
    /// `bounds`, which no cell past them reaches; none of one wholly past them: the cliffs', of no
    /// surface, then the water's, of the surface `water`.
    pub(crate) fn walls(
        &self,
        frame: CellFrame,
        bounds: Bounds,
        water: &DeclaredName,
    ) -> Vec<WallData> {
        let (low, high) = (bounds.min(), bounds.max());
        let wall = |rect: &CellRect, surface: Option<&DeclaredName>| {
            // The game's cell `[x, y]` spans its samples `x` to `x + 1` and `y` to `y + 1`, and
            // its north is the engine's `−z`.
            let [x0, z0] = frame.sample([*rect.columns.start(), *rect.rows.end() + 1])?;
            let [x1, z1] = frame.sample([*rect.columns.end() + 1, *rect.rows.start()])?;
            let (x, z) = ([x0, x1], [z0, z1]);
            let cut = |[from, to]: [Num; 2], axis: usize| [from.max(low[axis]), to.min(high[axis])];
            let ([x0, x1], [z0, z1]) = (cut(x, 0), cut(z, 1));
            (x0 < x1 && z0 < z1).then(|| WallData {
                layer: None,
                surface: surface.cloned(),
                points: [[x0, z0], [x1, z0], [x1, z1], [x0, z1]]
                    .map(MapPoint::Ground)
                    .to_vec(),
            })
        };
        let cliffs = self.cliffs.iter().filter_map(|rect| wall(rect, None));
        let water = self.water.iter().filter_map(|rect| wall(rect, Some(water)));
        cliffs.chain(water).collect()
    }
}

#[cfg(test)]
mod tests;
