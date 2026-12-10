use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::{SimComponent, StableId};
use campfire_states::{NotSent, Replication};
use campfire_units::UnitEntity;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// Who comes to a container: the units ordered to enter it, each whether it waits on the ground
/// for it to land, and whether it lands for them (04-capabilities/navigation.md, A flier lands
/// for its riders). The server's own notes, which no client reads, apart from the riders a client
/// is sent (04-capabilities/interaction.md, Boarders are a part of their own). Every
/// unit of a container type holds one from its spawn.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Boarding {
    boarders: Vec<Boarder>,
    lands: bool,
}

/// A unit ordered to enter a container: its stable id, and whether its entry found the container
/// in the air, and it waits for it to land.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Boarder {
    pub(crate) id: StableId,
    pub(crate) waits: bool,
}

impl Boarding {
    /// Notes `unit`, ordered to enter it, as one that comes; one that waits stays so.
    pub(crate) fn board(&mut self, unit: StableId) {
        if !self.boarders.iter().any(|boarder| boarder.id == unit) {
            self.boarders.push(Boarder {
                id: unit,
                waits: false,
            });
        }
    }

    /// Notes that `unit`'s entry found it in the air, so it waits for it to land.
    pub(crate) fn wait(&mut self, unit: StableId) {
        match self.boarders.iter_mut().find(|boarder| boarder.id == unit) {
            Some(boarder) => boarder.waits = true,
            None => self.boarders.push(Boarder {
                id: unit,
                waits: true,
            }),
        }
    }

    /// The units that come to it or wait for it, which `keep` keeps or drops.
    pub(crate) const fn boarders_mut(&mut self) -> &mut Vec<Boarder> {
        &mut self.boarders
    }

    /// Whether no unit comes to it or waits for it.
    pub(crate) const fn is_empty(&self) -> bool {
        self.boarders.is_empty()
    }

    /// Whether it lands for its riders.
    pub(crate) const fn lands(&self) -> bool {
        self.lands
    }

    pub(crate) const fn set_lands(&mut self, lands: bool) {
        self.lands = lands;
    }
}

impl SimComponent for Boarding {
    const NAME: &'static str = "interaction.boarding";
    type Host = UnitEntity;

    // Each unit comes to it once.
    fn check(&self, _: &World, _: Entity) -> bool {
        let before = |at: usize| self.boarders[..at].iter();
        (self.boarders.iter().enumerate())
            .all(|(at, boarder)| before(at).all(|noted| noted.id != boarder.id))
    }
}

impl Replication for Boarding {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use campfire_sim::StableId;

    use crate::boarding::{Boarder, Boarding};

    impl Boarding {
        /// A container's part of `boarders`, in their order, none waiting, with no rule of its
        /// own held: what a test of a restore's checks decodes.
        pub fn unchecked(boarders: impl IntoIterator<Item = StableId>) -> Self {
            let boarders = boarders.into_iter().map(|id| Boarder { id, waits: false });
            Self {
                boarders: boarders.collect(),
                lands: false,
            }
        }
    }
}
