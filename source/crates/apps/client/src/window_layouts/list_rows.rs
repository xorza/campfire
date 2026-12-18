use bevy::color::Color;
use bevy::ecs::component::Component;

/// The rows a screen shows in a list box or a combo box, and the place of the one chosen as they
/// come, if one is, which the player's choice then moves (02-engine-core.md, A list's rows are its
/// screen's), on its window's entity; a list spawns with none.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub(crate) struct ListRows {
    rows: Vec<ListRow>,
    chosen: Option<usize>,
}

/// A row of a list: its cell of each column, from the first; a cell past the list's columns is
/// not shown.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ListRow(Vec<ListCell>);

/// A cell of a row: its text, in its color.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ListCell {
    pub(crate) text: String,
    pub(crate) color: Color,
}

impl ListRows {
    /// The rows, the one at `place` chosen.
    pub(crate) fn chosen_at(self, place: usize) -> Self {
        assert!(place < self.rows.len(), "a chosen row is one of the list's");
        Self {
            chosen: Some(place),
            ..self
        }
    }

    /// The place of the row chosen as they come, if one is.
    pub(super) const fn chosen(&self) -> Option<usize> {
        self.chosen
    }

    /// Its rows, from the first.
    pub(crate) fn iter(&self) -> std::slice::Iter<'_, ListRow> {
        self.rows.iter()
    }

    /// How many rows it holds.
    pub(crate) const fn len(&self) -> usize {
        self.rows.len()
    }

    /// The row at `place`, none past its last.
    pub(super) fn get(&self, place: usize) -> Option<&ListRow> {
        self.rows.get(place)
    }
}

impl ListRow {
    /// Its cells, from the first column's.
    pub(crate) fn iter(&self) -> std::slice::Iter<'_, ListCell> {
        self.0.iter()
    }
}

impl FromIterator<ListRow> for ListRows {
    fn from_iter<I: IntoIterator<Item = ListRow>>(rows: I) -> Self {
        Self {
            rows: rows.into_iter().collect(),
            chosen: None,
        }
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
