use bevy::color::Color;
use bevy::ecs::component::Component;

/// The rows a screen shows in a list box or a combo box, on its window's entity; a list spawns
/// with none (shell.md, A list's rows are its screen's).
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub(super) struct ListRows(Vec<ListRow>);

/// A row of a list: its cell of each column, from the first; a cell past the list's columns is
/// not shown.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct ListRow(Vec<ListCell>);

/// A cell of a row: its text, in its color.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ListCell {
    pub(super) text: String,
    pub(super) color: Color,
}

impl ListRows {
    /// Its rows, from the first.
    pub(super) fn iter(&self) -> std::slice::Iter<'_, ListRow> {
        self.0.iter()
    }

    /// How many rows it holds.
    pub(super) const fn len(&self) -> usize {
        self.0.len()
    }

    /// The row at `place`, none past its last.
    pub(super) fn get(&self, place: usize) -> Option<&ListRow> {
        self.0.get(place)
    }
}

impl ListRow {
    /// Its cells, from the first column's.
    pub(super) fn iter(&self) -> std::slice::Iter<'_, ListCell> {
        self.0.iter()
    }
}

impl FromIterator<ListRow> for ListRows {
    fn from_iter<I: IntoIterator<Item = ListRow>>(rows: I) -> Self {
        Self(rows.into_iter().collect())
    }
}

impl<const N: usize> From<[ListRow; N]> for ListRows {
    fn from(rows: [ListRow; N]) -> Self {
        rows.into_iter().collect()
    }
}

impl<'a> IntoIterator for &'a ListRows {
    type Item = &'a ListRow;
    type IntoIter = std::slice::Iter<'a, ListRow>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl FromIterator<ListCell> for ListRow {
    fn from_iter<I: IntoIterator<Item = ListCell>>(cells: I) -> Self {
        Self(cells.into_iter().collect())
    }
}

impl<const N: usize> From<[ListCell; N]> for ListRow {
    fn from(cells: [ListCell; N]) -> Self {
        cells.into_iter().collect()
    }
}

impl<'a> IntoIterator for &'a ListRow {
    type Item = &'a ListCell;
    type IntoIter = std::slice::Iter<'a, ListCell>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
