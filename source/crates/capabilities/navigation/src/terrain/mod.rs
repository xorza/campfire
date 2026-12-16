use campfire_geometry::Grid;
use campfire_units::{Layer, MapBook, Wall};
use campfire_values::NameId;

use crate::deck_book::DeckBook;

/// The cells of the pathing grid the map's walls block, layer by layer, one bit a cell, those its
/// low decks block on the layer they lie over among them, and the map's decks, which open the
/// deck layer: derived from the map once, as the walls and the map's decks never change.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct WallGrid {
    /// Words of cells a layer.
    words: usize,
    /// Each layer's blocked cells, from the first layer to the last a wall stands on.
    blocked: Vec<u64>,
    decks: DeckBook,
}

impl WallGrid {
    /// The cells of `grid` that `walls` block, and those `decks` block below them over `map`'s
    /// ground.
    pub(crate) fn new(grid: &Grid, walls: &[Wall], decks: &DeckBook, map: &MapBook) -> Self {
        let words = grid.cells().div_ceil(64);
        let over = decks.layer.as_ref().filter(|layer| !layer.decks.is_empty());
        let layers = walls
            .iter()
            .map(|wall| wall.layer.index() + 1)
            .chain(over.map(|layer| layer.over.index() + 1))
            .max()
            .unwrap_or(0);
        let mut blocked = vec![0; words * layers];
        for wall in walls {
            let layer = wall.layer.index();
            let cells = &mut blocked[layer * words..(layer + 1) * words];
            grid.polygon_cells(&wall.area, |cell| cells[cell / 64] |= 1 << (cell % 64));
        }
        if let Some(layer) = over {
            let at = layer.over.index();
            let cells = &mut blocked[at * words..(at + 1) * words];
            layer.low_cells(grid, map, |cell| cells[cell / 64] |= 1 << (cell % 64));
        }
        Self {
            words,
            blocked,
            decks: decks.clone(),
        }
    }

    /// The map's decks, which open the deck layer's cells.
    pub(crate) const fn decks(&self) -> &DeckBook {
        &self.decks
    }

    /// The cells the walls of `layer` block; none for a layer with no wall.
    pub(crate) fn blocked(&self, layer: Layer) -> Option<&[u64]> {
        let at = layer.index();
        let cells = self.blocked.get(at * self.words..(at + 1) * self.words)?;
        cells.iter().any(|&word| word != 0).then_some(cells)
    }
}

#[cfg(test)]
mod tests;
