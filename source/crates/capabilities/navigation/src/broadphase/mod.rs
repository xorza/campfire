use campfire_geometry::{CellKey, CellLevels};

use crate::body_index::BodyIndex;
use crate::collider::Collider;
use crate::collider::contact::{Contact, ContactBodies};

/// Finds the pairs of bodies that meet on a layer within each other's personal space,
/// `Collider::near`'s. Two walkers come from a sort of the walkers by group, level and cell, in
/// levels by size from a base cell twice the narrowest walker's space: a walker goes into the least
/// level whose cell is twice its space, so two of one level that are near sit in the same cell or
/// in cells side by side, and each occupied cell pairs its own walkers, and those of the cell to
/// its right and of the three below it, so each pair of cells is visited once; cursors that only
/// move forward find those cells. A walker and one of a coarser level that are near lie less than
/// the coarser cell apart, so each occupied cell pairs its walkers with those of the nine cells
/// around its own at each coarser level of its layer; a wide walker so costs its own level's few
/// cells, not every walker's. A sort, not a grid over the map, as a map may be wide and its bodies
/// few; each walker's cell is one `CellKey` above its index, so the sort and every search compare
/// one number, as `BodyGrid`'s do. A walker and a static body come from the static index, so a wide
/// structure does not make the cells wide, two static bodies never part, and the colliders hold the
/// walkers alone. The buffers stay between ticks, so a tick allocates nothing once they have grown,
/// and costs `n log n` and the pairs of bodies in cells side by side.
#[derive(Debug, Default)]
pub(crate) struct Broadphase {
    /// Each walker's cell above its index, sorted by layer, level and cell, row by row, then by
    /// index.
    entries: Vec<Entry>,
    /// The occupied cells, in the order of `entries`, each with its run of entries.
    cells: Vec<Cell>,
    contacts: Vec<Contact>,
}

/// A walker's cell, the high half, above its index among the colliders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Entry(u128);

/// An occupied cell, and the run of `entries` in it.
#[derive(Debug, Clone, Copy)]
struct Cell {
    key: CellKey,
    start: usize,
    end: usize,
}

impl Entry {
    fn new(cell: CellKey, index: usize) -> Self {
        let index = u64::try_from(index).expect("colliders fit u64");
        Self((u128::from(cell.to_bits()) << 64) | u128::from(index))
    }

    const fn cell(self) -> CellKey {
        CellKey::from_bits((self.0 >> 64) as u64)
    }

    const fn index(self) -> usize {
        self.0 as u64 as usize
    }
}

impl Broadphase {
    /// The pairs of the walkers `colliders`, sorted by stable id, and of a walker and a static body
    /// of `statics`, that are near as they stand now, by the stable ids of the two, the lower
    /// first: the pairs a check of every pair finds, in its order.
    pub(crate) fn contacts(&mut self, colliders: &[Collider], statics: &BodyIndex) -> &[Contact] {
        self.entries.clear();
        self.cells.clear();
        self.contacts.clear();
        let Some(levels) = Self::levels(colliders) else {
            return &self.contacts;
        };
        let walkers = colliders.iter().enumerate();
        self.entries
            .extend(walkers.clone().map(|(index, collider)| {
                let level = levels.level(collider.space());
                let cell = CellKey::new(
                    collider.group.get(),
                    level,
                    levels.index(level, collider.point.z.to_bits()),
                    levels.index(level, collider.point.x.to_bits()),
                );
                Entry::new(cell, index)
            }));
        self.entries.sort_unstable();
        for (at, entry) in self.entries.iter().enumerate() {
            match self.cells.last_mut() {
                Some(cell) if cell.key == entry.cell() => cell.end = at + 1,
                _ => self.cells.push(Cell {
                    key: entry.cell(),
                    start: at,
                    end: at + 1,
                }),
            }
        }
        let (mut below, mut level_end) = (0, 0);
        for (at, &cell) in self.cells.iter().enumerate() {
            let run = &self.entries[cell.start..cell.end];
            for (offset, a) in run.iter().enumerate() {
                for b in &run[offset + 1..] {
                    Self::check(colliders, a.index(), b.index(), &mut self.contacts);
                }
            }
            let key = cell.key;
            let right = self
                .cells
                .get(at + 1)
                .filter(|next| next.key == key.beside(0, 1));
            let (first, last) = (key.beside(1, -1), key.beside(1, 1));
            while self.cells.get(below).is_some_and(|other| other.key < first) {
                below += 1;
            }
            let under = self.cells[below..]
                .iter()
                .take_while(|other| other.key <= last);
            for other in right.into_iter().chain(under) {
                Self::pair(
                    colliders,
                    run,
                    &self.entries[other.start..other.end],
                    &mut self.contacts,
                );
            }
            if at == level_end {
                level_end = at + Self::level_len(&self.cells[at..]);
            }
            let coarser = &self.cells[level_end..];
            Self::across(colliders, coarser, &self.entries, cell, &mut self.contacts);
        }
        for (walker, collider) in walkers {
            statics.near(
                collider.walker(),
                collider.point,
                collider.fixed_space(),
                |&body| {
                    if collider.near_fixed(&body) {
                        let (first, second) = if collider.id < body.id {
                            (collider.id, body.id)
                        } else {
                            (body.id, collider.id)
                        };
                        self.contacts.push(Contact {
                            first,
                            second,
                            bodies: ContactBodies::Static { walker, body },
                        });
                    }
                },
            );
        }
        self.contacts
            .sort_unstable_by_key(|contact| (contact.first, contact.second));
        &self.contacts
    }

    /// The levels of the cells: from a base twice the narrowest space of the walkers; `None` with
    /// none, as no two static bodies part.
    fn levels(colliders: &[Collider]) -> Option<CellLevels> {
        let narrowest = colliders.iter().map(Collider::space).min()?;
        Some(CellLevels::new(narrowest + narrowest))
    }

    /// Checks the walkers of `cell` against those of the nine cells around its own at each coarser
    /// level of its layer, whose cells lead `coarser`, level by level.
    fn across(
        colliders: &[Collider],
        coarser: &[Cell],
        entries: &[Entry],
        cell: Cell,
        contacts: &mut Vec<Contact>,
    ) {
        let (key, run) = (cell.key, &entries[cell.start..cell.end]);
        let mut level = coarser;
        while let Some(first) = level.first().map(|other| other.key)
            && first.layer() == key.layer()
        {
            let around = key.within(first.level());
            for rows in -1..=1 {
                let (from, to) = (around.beside(rows, -1), around.beside(rows, 1));
                let start = level.partition_point(|other| other.key < from);
                let near = level[start..].iter().take_while(|other| other.key <= to);
                for other in near {
                    Self::pair(colliders, run, &entries[other.start..other.end], contacts);
                }
            }
            level = &level[Self::level_len(level)..];
        }
    }

    /// How many of `cells` lead it in the layer and level of its first.
    fn level_len(cells: &[Cell]) -> usize {
        let Some(first) = cells.first().map(|cell| cell.key) else {
            return 0;
        };
        cells.partition_point(|cell| cell.key.same_level(first))
    }

    /// Checks each walker of `run` against each of `others`.
    fn pair(colliders: &[Collider], run: &[Entry], others: &[Entry], contacts: &mut Vec<Contact>) {
        for a in run {
            for b in others {
                Self::check(colliders, a.index(), b.index(), contacts);
            }
        }
    }

    /// Records the contact of the walkers `a` and `b` when they are near.
    fn check(colliders: &[Collider], a: usize, b: usize, contacts: &mut Vec<Contact>) {
        if colliders[a].near_walker(&colliders[b]) {
            let (first, second) = (a.min(b), a.max(b));
            contacts.push(Contact {
                first: colliders[first].id,
                second: colliders[second].id,
                bodies: ContactBodies::Walkers { first, second },
            });
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use bevy_ecs::entity::Entity;
    use bevy_ecs::world::World;
    use campfire_geometry::Shape;
    use campfire_geometry::internals::KernelScene;
    use campfire_math::{Num, Vec3};
    use campfire_sim::{IdAllocator, StableId};
    use campfire_units::{Layer, Surfaces};

    use crate::body_index::opening::BodyOpening;
    use crate::body_index::{BodyIndex, IndexedBody};
    use crate::collider::Collider;
    use crate::gait::Stepping;

    /// A body of a bench's or a test's scene, a walker's or one that stands: where it stands,
    /// its shape, a circle for a walker, its layer, whether it may be pushed, and whether it
    /// walks.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) struct SceneUnit {
        pub(crate) id: StableId,
        pub(crate) entity: Entity,
        pub(crate) point: Vec3,
        pub(crate) shape: Shape,
        pub(crate) layer: Layer,
        pub(crate) movable: bool,
        pub(crate) walking: bool,
    }

    impl SceneUnit {
        /// The collider of it, a body that may be pushed, of weight 1, no team and no way.
        pub(crate) fn collider(&self) -> Option<Collider> {
            let Shape::Circle(radius) = self.shape else {
                return None;
            };
            self.movable.then(|| Collider {
                id: self.id,
                entity: self.entity,
                point: self.point,
                radius: radius.get(),
                room: radius.get(),
                layers: self.layer.into(),
                group: self.layer,
                tramples: false,
                surfaces: Surfaces::FIRST,
                walking: self.walking,
                passing: false,
                weight: Num::ONE,
                way: None,
                team: None,
                leaving: false,
                ignores: None,
                going: None,
                stepping: Stepping::NONE,
                pinned: false,
            })
        }

        /// Its body as an index holds it.
        pub(crate) fn indexed(&self) -> IndexedBody {
            IndexedBody {
                id: self.id,
                position: self.point,
                shape: self.shape,
                layers: self.layer.into(),
                opening: BodyOpening::NONE,
            }
        }
    }

    /// `count` bodies from `seed`: each at a whole centimeter within `span` meters of the origin
    /// on both axes, of a radius from 0.2 to 1.19 m, on one of `layers` layers, and that may be
    /// pushed, and walks, at random. A scene of one layer draws no layer. With `boxes`, a body
    /// that may not be pushed is a box as wide and as deep as its circle, at a whole degree.
    pub(crate) fn scene(
        seed: u64,
        count: usize,
        span: u64,
        layers: u8,
        boxes: bool,
    ) -> Vec<SceneUnit> {
        let mut ids = IdAllocator::default();
        let mut world = World::new();
        let bodies = KernelScene::new(seed).bodies(count, span, layers, boxes);
        bodies
            .into_iter()
            .map(|body| SceneUnit {
                id: ids.allocate(),
                entity: world.spawn_empty().id(),
                point: body.point,
                shape: body.shape,
                layer: Layer::new(body.layer),
                movable: body.movable,
                walking: body.walking,
            })
            .collect()
    }

    /// The colliders of the bodies of `scene` that may be pushed, by stable id.
    pub(crate) fn walkers(scene: &[SceneUnit]) -> Vec<Collider> {
        scene.iter().filter_map(SceneUnit::collider).collect()
    }

    /// The static index of the bodies of `scene` that may not be pushed.
    pub(crate) fn statics(scene: &[SceneUnit]) -> BodyIndex {
        let mut index = BodyIndex::default();
        index.update(&static_bodies(scene));
        index
    }

    /// The bodies of `scene` that may not be pushed, as the static index holds them, by stable
    /// id.
    pub(crate) fn static_bodies(scene: &[SceneUnit]) -> Vec<IndexedBody> {
        scene
            .iter()
            .filter(|body| !body.movable)
            .map(SceneUnit::indexed)
            .collect()
    }
}

#[cfg(test)]
mod tests;
