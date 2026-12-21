use bevy_ecs::change_detection::{DetectChangesMut, Mut};
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_sim::{EntityIndex, SimComponent, StableId};
use campfire_states::{Replication, SentPredicted};
use campfire_units::UnitEntity;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::door_times::DoorTimes;
use crate::doors::Doors;
use crate::held_places::{HeldPlaces, ProducerPlaces};

/// The producer and its place a unit was made at, which it holds while it lives
/// (04-capabilities/production.md, A jet holds a place): one half of a pairing with the producer's
/// `HeldPlaces`, so only `production` makes or moves one, and any other crate reads it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MadeAt {
    producer: StableId,
    place: u8,
}

impl MadeAt {
    pub(crate) const fn new(producer: StableId, place: u8) -> Self {
        Self { producer, place }
    }

    pub const fn producer(self) -> StableId {
        self.producer
    }

    pub const fn place(self) -> u8 {
        self.place
    }
}

/// A unit made at a producer that is gone, taken in at a free place of another: the contract by
/// which an airfield takes in a unit of a gone one (04-capabilities/airfields.md, A jet goes home).
#[derive(Debug)]
pub struct Rehome<'a, 'w> {
    /// The unit and where it was made.
    pub unit: StableId,
    pub made: &'a mut Mut<'w, MadeAt>,
    /// The producer that takes it in, its free place, and that producer's held places.
    pub producer: StableId,
    pub place: u8,
    pub held: &'a mut HeldPlaces,
    /// The producer's doors and their times, when it has doors.
    pub doors: Option<(&'a mut Doors, DoorTimes)>,
    pub now: Tick,
}

impl Rehome<'_, '_> {
    /// Frees the place the unit held at `left`, the producer it was made at when that one stands,
    /// as Zero Hour's `doLandingCommand` releases the old place; holds the new place for the unit,
    /// holds its door open, as Zero Hour's `reserveSpace` holds it open; and makes the unit the new
    /// producer's. So a unit holds one place of the match (04-capabilities/production.md, A jet
    /// holds a place).
    pub fn apply(self, left: Option<ProducerPlaces<'_>>) {
        if let Some(mut left) = left {
            left.release(self.made.place(), self.unit, self.now);
        }
        self.held.hold(self.place, self.unit);
        if let Some((doors, times)) = self.doors {
            doors.hold(self.place, self.now, times);
        }
        self.made.set_if_neq(MadeAt {
            producer: self.producer,
            place: self.place,
        });
    }
}

impl SimComponent for MadeAt {
    const NAME: &'static str = "production.made_at";
    type Host = UnitEntity;

    // A place of its producer, which each later read of the place indexes; any place of a
    // producer that is gone, which nothing reads.
    fn check(&self, world: &World, _: Entity) -> bool {
        let producer = world.resource::<EntityIndex>().get(self.producer);
        producer.is_none_or(|producer| {
            let held = world.get::<HeldPlaces>(producer);
            held.is_some_and(|held| usize::from(self.place) < held.count())
        })
    }
}

impl Replication for MadeAt {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use campfire_sim::StableId;

    use crate::made_at::MadeAt;

    impl MadeAt {
        /// A unit's making at the place `place` of `producer`, as a test places one by hand.
        pub const fn of(producer: StableId, place: u8) -> Self {
            Self::new(producer, place)
        }
    }
}
