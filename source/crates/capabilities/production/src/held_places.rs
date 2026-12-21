use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_declarations::ById;
use campfire_sim::{SimComponent, StableId};
use campfire_states::{Replication, SentPredicted};
use campfire_units::UnitEntity;
use campfire_values::ActionId;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::doors::Doors;
use crate::producer_spec::ProducerSpec;
use crate::queued_spec::QueuedSpec;
use crate::train_queue::TrainQueue;

/// The unit each of a producer's places holds, by place: the unit its train made there, while it
/// lives (04-capabilities/production.md, A jet holds a place).
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HeldPlaces(Box<[Option<StableId>]>);

impl HeldPlaces {
    /// `count` places, each free.
    pub(crate) fn free_of(count: usize) -> Self {
        Self(vec![None; count].into())
    }

    /// How many places it has, held or free.
    pub(crate) const fn count(&self) -> usize {
        self.0.len()
    }

    /// The first free place, none while each holds a unit.
    pub fn free(&self) -> Option<u8> {
        let at = self.0.iter().position(Option::is_none)?;
        Some(u8::try_from(at).expect("a producer's places fit u8"))
    }

    /// Whether `action` may join `queue`: one `queued` says takes no place always, and a train at
    /// a place while a place is free of a unit and of each train at a place the queue holds, as
    /// Zero Hour reserves a place as the train queues (04-capabilities/production.md, A train at a
    /// place reserves it as it queues).
    pub fn admits(
        &self,
        action: ActionId,
        queue: &TrainQueue,
        queued: &ById<ActionId, QueuedSpec>,
    ) -> bool {
        let takes_place = |action| queued.get(action).is_some_and(|spec| spec.takes_place());
        if !takes_place(action) {
            return true;
        }
        let free = self.0.iter().filter(|held| held.is_none()).count();
        let reserved = queue.entries().iter();
        free > reserved.filter(|entry| takes_place(entry.action)).count()
    }

    /// Each place that holds a unit.
    pub(crate) fn held(&self) -> impl Iterator<Item = u8> {
        let held = self.0.iter().enumerate().filter(|(_, held)| held.is_some());
        held.map(|(at, _)| u8::try_from(at).expect("a producer's places fit u8"))
    }

    /// The unit the place `place` holds.
    pub fn holder(&self, place: u8) -> Option<StableId> {
        self.0.get(usize::from(place)).copied().flatten()
    }

    /// Holds the free place `place` for `unit`.
    pub(crate) fn hold(&mut self, place: u8, unit: StableId) {
        let held = &mut self.0[usize::from(place)];
        debug_assert!(held.is_none(), "a train is made at a free place");
        *held = Some(unit);
    }

    /// Frees the place `place` of `unit`; whether it held it, which no unit does of a place the
    /// producer lacks, as a restored unit may name one. Only `ProducerPlaces::release` calls it,
    /// which lets the place's door close too.
    pub(crate) fn release(&mut self, place: u8, unit: StableId) -> bool {
        let Some(held) = self.0.get_mut(usize::from(place)) else {
            return false;
        };
        let holds = *held == Some(unit);
        if holds {
            *held = None;
        }
        holds
    }
}

/// A producer's places and its doors, when it has doors, as what frees a place holds them: the
/// one way a place frees, so its door closes as it does (04-capabilities/airfields.md, Airfields
/// asks the owners of what it changes).
#[derive(Debug)]
pub struct ProducerPlaces<'a> {
    held: &'a mut HeldPlaces,
    doors: Option<&'a mut Doors>,
}

impl<'a> ProducerPlaces<'a> {
    pub const fn new(held: &'a mut HeldPlaces, doors: Option<&'a mut Doors>) -> Self {
        Self { held, doors }
    }

    /// Frees the place `place` of `unit`, and lets the place's door close from `at`; whether the
    /// unit held it, which it does no more at a second release, which frees nothing.
    pub fn release(&mut self, place: u8, unit: StableId, at: Tick) -> bool {
        let held = self.held.release(place, unit);
        if held && let Some(doors) = &mut self.doors {
            doors.release(place, at, self.held.held());
        }
        held
    }
}

impl SimComponent for HeldPlaces {
    const NAME: &'static str = "production.held_places";
    type Host = UnitEntity;

    // As many places as its type's production names.
    fn check(&self, world: &World, entity: Entity) -> bool {
        ProducerSpec::of_unit(world, entity).is_some_and(|spec| spec.places.len() == self.0.len())
    }
}

impl Replication for HeldPlaces {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use campfire_sim::StableId;

    use crate::held_places::HeldPlaces;

    impl HeldPlaces {
        /// Places of `holders`, by place, each the unit it holds or free.
        pub fn of(holders: impl IntoIterator<Item = Option<StableId>>) -> Self {
            Self(holders.into_iter().collect())
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_sim::IdAllocator;

    use super::*;

    #[test]
    fn a_place_frees_only_of_the_unit_that_holds_it() {
        let mut ids = IdAllocator::default();
        let [first, second] = [(); 2].map(|()| ids.allocate());
        let both = || HeldPlaces::of([Some(first), Some(second)]);
        let mut places = both();
        // No unit holds a place the producer lacks, the third of two, nor another unit's.
        assert!(!places.release(2, first));
        assert!(!places.release(1, first));
        assert_eq!(places, both());
        assert!(places.release(1, second));
        assert_eq!(places, HeldPlaces::of([Some(first), None]));
        assert_eq!((places.count(), places.free()), (2, Some(1)));
    }
}
