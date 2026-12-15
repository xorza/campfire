use std::sync::Arc;

use campfire_geometry::Grid;
use campfire_units::Layer;

use crate::walker::Walker;
use crate::walker_kinds::WalkerKinds;

/// The pathing grid's cells, its kinds of walker and the cells the walls block each kind from,
/// which no body changes: what the script view keeps of the grid for its searches for room,
/// sharing the grid's walled cells, and takes again only when the grid is built anew.
#[derive(Debug, Clone)]
pub(crate) struct WalledCells {
    grid: Grid,
    walkers: WalkerKinds,
    /// Each kind's walled cells, one bit a cell, kind after kind, as the pathing grid keeps them.
    walled: Arc<[u64]>,
}

/// A kind of walker, and the cells of the grid the walls block it from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct WalkerWalls<'a> {
    pub(crate) walker: Walker,
    pub(crate) walled: &'a [u64],
}

impl WalledCells {
    pub(crate) const fn new(grid: Grid, walkers: WalkerKinds, walled: Arc<[u64]>) -> Self {
        Self {
            grid,
            walkers,
            walled,
        }
    }

    /// Whether it holds `walled`, the pathing grid's own walled cells.
    pub(crate) fn shares(&self, walled: &Arc<[u64]>) -> bool {
        Arc::ptr_eq(&self.walled, walled)
    }

    pub(crate) const fn grid(&self) -> &Grid {
        &self.grid
    }

    /// The widest kind of walker of `layer`; none for a layer no kind walks.
    pub(crate) fn widest(&self, layer: Layer) -> Option<WalkerWalls<'_>> {
        let at = self
            .walkers
            .iter()
            .rposition(|walker| walker.layer == layer)?;
        let words = self.grid.cells().div_ceil(64);
        Some(WalkerWalls {
            walker: self.walkers.iter().nth(at).copied()?,
            walled: &self.walled[at * words..(at + 1) * words],
        })
    }
}
