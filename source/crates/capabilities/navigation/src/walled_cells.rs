use std::sync::Arc;

use campfire_geometry::Grid;
use campfire_math::Vec3;
use campfire_units::Layer;

use crate::kind_room::KindRoom;
use crate::walker::Walker;
use crate::walker_kinds::WalkerKinds;

/// The pathing grid's cells, its kinds of walker, their rooms, and the cells the walls block each
/// kind from, which no body changes: what the script view keeps of the grid for its searches for
/// room, sharing the grid's rooms and walled cells, and takes again only when the grid is built
/// anew.
#[derive(Debug, Clone)]
pub(crate) struct WalledCells {
    grid: Grid,
    walkers: WalkerKinds,
    rooms: Arc<[KindRoom]>,
    /// Each kind's walled cells, one bit a cell, kind after kind, as the pathing grid keeps them.
    walled: Arc<[u64]>,
}

/// A kind of walker's room, and the points of its lattice the walls block it from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct WalkerWalls<'a> {
    pub(crate) room: KindRoom,
    pub(crate) walled: &'a [u64],
}

impl WalkerWalls<'_> {
    /// Whether the walls block the kind from the point of its lattice nearest `point`, or `point`
    /// lies off the grid.
    pub(crate) fn walled_at(&self, point: Vec3) -> bool {
        let Some(cell) = self.room.lattice().cell_of(point) else {
            return true;
        };
        self.walled[cell / 64] & (1 << (cell % 64)) != 0
    }
}

impl WalledCells {
    pub(crate) const fn new(
        grid: Grid,
        walkers: WalkerKinds,
        rooms: Arc<[KindRoom]>,
        walled: Arc<[u64]>,
    ) -> Self {
        Self {
            grid,
            walkers,
            rooms,
            walled,
        }
    }

    /// Whether it holds `walled`, the pathing grid's own walled cells.
    pub(crate) fn shares(&self, walled: &Arc<[u64]>) -> bool {
        Arc::ptr_eq(&self.walled, walled)
    }

    /// The room of the kind `walker`, and its walled cells; none for a walker of no kind.
    pub(crate) fn room_of(&self, walker: Walker) -> Option<WalkerWalls<'_>> {
        let at = self.walkers.position(walker)?;
        let words = self.grid.cells().div_ceil(64);
        Some(WalkerWalls {
            room: self.rooms[at],
            walled: &self.walled[at * words..(at + 1) * words],
        })
    }

    /// Each room of a kind of walker of `layer` once, of the kinds by radius, the narrowest
    /// first; none for a layer no kind walks.
    pub(crate) fn rooms(&self, layer: Layer) -> impl Iterator<Item = WalkerWalls<'_>> {
        let words = self.grid.cells().div_ceil(64);
        let mut last = None;
        (self.walkers.iter().enumerate())
            .filter(move |(_, walker)| walker.layer == layer)
            .filter_map(move |(at, _)| {
                let room = self.rooms[at];
                (last.replace(room) != Some(room)).then(|| WalkerWalls {
                    room,
                    walled: &self.walled[at * words..(at + 1) * words],
                })
            })
    }
}
