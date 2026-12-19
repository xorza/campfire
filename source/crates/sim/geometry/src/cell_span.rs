use std::ops::Range;

/// A rectangle of a grid's cells, whole rows of whole columns: those an area of the ground covers
/// (`Grid::span_of`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CellSpan {
    /// The cells in a row of the grid.
    width: usize,
    columns: Range<usize>,
    rows: Range<usize>,
}

impl CellSpan {
    /// The cells of `columns` and `rows` of a grid of `width` cells a row.
    pub(crate) fn new(width: usize, columns: Range<usize>, rows: Range<usize>) -> Self {
        debug_assert!(columns.end <= width, "a span of the grid's columns");
        Self {
            width,
            columns,
            rows,
        }
    }

    /// The columns it spans.
    pub const fn columns(&self) -> &Range<usize> {
        &self.columns
    }

    /// The rows it spans.
    pub const fn rows(&self) -> &Range<usize> {
        &self.rows
    }

    /// Whether it holds `cell`, a cell of its grid.
    pub fn holds(&self, cell: usize) -> bool {
        self.columns.contains(&(cell % self.width)) && self.rows.contains(&(cell / self.width))
    }

    /// The cells of `run`, a run of one row of its grid that is not empty, that it holds; none
    /// where it holds none of them.
    pub fn clip(&self, run: Range<usize>) -> Option<Range<usize>> {
        debug_assert!(run.start < run.end, "a run holds a cell");
        let row = run.start / self.width;
        debug_assert_eq!(row, (run.end - 1) / self.width, "a run lies in one row");
        if !self.rows.contains(&row) {
            return None;
        }
        let first = row * self.width;
        let start = run.start.max(first + self.columns.start);
        let end = run.end.min(first + self.columns.end);
        (start < end).then_some(start..end)
    }

    /// Each row's run of its cells, rows in order.
    pub fn runs(&self) -> impl ExactSizeIterator<Item = Range<usize>> + use<> {
        let Self { width, columns, .. } = self.clone();
        (self.rows.clone()).map(move |row| {
            let first = row * width;
            first + columns.start..first + columns.end
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Columns 1 and 2 and rows 1 and 2 of a grid 4 cells wide: the cells 5, 6, 9 and 10.
    #[test]
    fn a_span_clips_each_row_to_its_columns() {
        let span = CellSpan::new(4, 1..3, 1..3);
        assert_eq!(span.runs().collect::<Vec<_>>(), [5..7, 9..11]);
        let held: Vec<usize> = (0..16).filter(|&cell| span.holds(cell)).collect();
        assert_eq!(held, [5, 6, 9, 10]);
        for (run, clipped) in [
            (4..8, Some(5..7)),
            (6..7, Some(6..7)),
            (8..10, Some(9..10)),
            (10..12, Some(10..11)),
            (4..5, None),
            (7..8, None),
            (0..4, None),
            (12..16, None),
        ] {
            assert_eq!(span.clip(run.clone()), clipped, "{run:?}");
        }
    }
}
