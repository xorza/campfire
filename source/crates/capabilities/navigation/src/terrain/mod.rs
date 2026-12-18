use campfire_geometry::Grid;
use campfire_units::{Layer, MapBook, Surface, Wall};

use crate::deck_book::DeckBook;
use crate::walker::Walker;

/// The cells of the pathing grid the map's walls cover, one bit a cell: on each layer, those of
/// the walls of no surface, and those its low decks block on the layer they lie over among them,
/// and those of each surface's walls apart; and the map's decks, which open the deck layer:
/// derived from the map once, as the walls and the map's decks never change.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct WallGrid {
    /// Words of cells a set.
    words: usize,
    /// Each set's cells, set after set, as `sets` lists them.
    cells: Vec<u64>,
    /// The layer and the surface, none for the walls that block every walker, of each set, each
    /// once, in order.
    sets: Vec<(Layer, Option<Surface>)>,
    decks: DeckBook,
}

impl WallGrid {
    /// The cells of `grid` that `walls` cover, and those `decks` block below them over `map`'s
    /// ground.
    pub(crate) fn new(grid: &Grid, walls: &[Wall], decks: &DeckBook, map: &MapBook) -> Self {
        let words = grid.cells().div_ceil(64);
        let over = decks.layer.as_ref().filter(|layer| !layer.decks.is_empty());
        let mut sets: Vec<(Layer, Option<Surface>)> = walls
            .iter()
            .map(|wall| (wall.layer, wall.surface))
            .chain(over.map(|layer| (layer.over, None)))
            .collect();
        sets.sort_unstable();
        sets.dedup();
        let mut cells = vec![0; words * sets.len()];
        let span = |key: (Layer, Option<Surface>)| {
            let at = sets.binary_search(&key).expect("each wall's set is listed");
            at * words..(at + 1) * words
        };
        for wall in walls {
            let cells = &mut cells[span((wall.layer, wall.surface))];
            grid.polygon_cells(&wall.area, |cell| cells[cell / 64] |= 1 << (cell % 64));
        }
        if let Some(layer) = over {
            let cells = &mut cells[span((layer.over, None))];
            layer.low_cells(grid, map, |cell| cells[cell / 64] |= 1 << (cell % 64));
        }
        Self {
            words,
            cells,
            sets,
            decks: decks.clone(),
        }
    }

    /// The map's decks, which open the deck layer's cells.
    pub(crate) const fn decks(&self) -> &DeckBook {
        &self.decks
    }

    /// The cells of `grid`, its own, the walls block `walker` from: on its layer, those of the
    /// walls of no surface and of the surfaces it does not move on, and, for one that does not
    /// move on the first, every cell no wall of a surface covers, as those lie on the ground
    /// (04-capabilities/navigation.md, A walker moves on its surfaces); none when they block none.
    pub(crate) fn blocked(&self, grid: &Grid, walker: Walker) -> Option<Vec<u64>> {
        let words = self.words;
        let on_layer = (self.sets.iter().enumerate())
            .filter(|(_, (layer, _))| *layer == walker.layer)
            .map(|(at, &(_, surface))| (surface, &self.cells[at * words..(at + 1) * words]));
        let mut blocked = vec![0; words];
        let mut surfaced = (!walker.grounded()).then(|| vec![0; words]);
        for (surface, cells) in on_layer {
            let blocks = surface.is_none_or(|surface| !walker.surfaces.holds(surface));
            if blocks {
                blocked
                    .iter_mut()
                    .zip(cells)
                    .for_each(|(word, cell)| *word |= cell);
            }
            if let (Some(surfaced), Some(_)) = (&mut surfaced, surface) {
                surfaced
                    .iter_mut()
                    .zip(cells)
                    .for_each(|(word, cell)| *word |= cell);
            }
        }
        if let Some(surfaced) = surfaced {
            for (at, (word, covered)) in blocked.iter_mut().zip(surfaced).enumerate() {
                let past = grid.cells().saturating_sub(at * 64);
                let held = if past >= 64 { !0 } else { (1 << past) - 1 };
                *word |= !covered & held;
            }
        }
        blocked.iter().any(|&word| word != 0).then_some(blocked)
    }
}

#[cfg(test)]
mod tests;
