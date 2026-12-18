use campfire_geometry::Grid;
use campfire_math::{Distance, Num};
use campfire_units::Deck;

/// The corridor of `deck` on `grid` for a walker whose room reaches `reach`: the cells of the deck
/// layer it may stand in there (04-capabilities/navigation.md, A deck opens a corridor of cells).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Corridor<'a> {
    pub(crate) deck: &'a Deck,
    pub(crate) grid: &'a Grid,
    pub(crate) reach: Distance,
}

impl Corridor<'_> {
    /// Calls `mark` with each of its cells, as `DeckLayer::corridor_cells` gives them.
    pub(crate) fn cells(&self, mark: impl FnMut(usize)) {
        let inset = self.reach.get();
        self.deck.cells(self.grid, self.lengthen(), inset, mark);
    }

    /// Calls `mark` with each of its cells past the deck's ends, as `DeckLayer::entry_cells` gives
    /// them.
    pub(crate) fn entries(&self, mut mark: impl FnMut(usize)) {
        self.cells(|cell| {
            let center = self.grid.center(cell, Num::ZERO);
            if !self.deck.spans([center.x, center.z]) {
                mark(cell);
            }
        });
    }

    /// Whether the deck holds up its walker, of the deck's layer, at `point`, `[x, z]`: anywhere
    /// across it, and past its ends a cell farther than the corridor's farthest cell, as a walker
    /// takes its leg's layer within a step of the cell's center (04-capabilities/navigation.md, A
    /// deck holds a walker past its corridor).
    pub(crate) fn holds_up(&self, point: [Num; 2]) -> bool {
        let past = self.lengthen() + self.grid.cell();
        self.deck.holds(point, past, Num::ZERO)
    }

    /// How far it reaches past each of the deck's ends.
    fn lengthen(&self) -> Num {
        self.reach.get() + self.grid.cell() * 2
    }
}

#[cfg(test)]
mod tests;
