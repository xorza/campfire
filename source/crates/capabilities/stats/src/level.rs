use std::num::NonZeroU32;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::observer::On;
use bevy_ecs::query::Allow;
use bevy_ecs::system::Query;
use bevy_ecs::world::{DeferredWorld, World};
use campfire_sim::{Restoring, SimComponent, Unpredicted};
use campfire_states::{Replication, SentPredicted};
use campfire_units::UnitEntity;
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::level_raised::LevelRaised;
use crate::stat_book::StatBook;
use crate::unit_stats::UnitStats;

/// A unit's level, from 1: its type's stats grow with it. Its stats, which it requires, exist
/// exactly when it does, on every path, a spawn, a restore and a client's replication. A snapshot
/// is untrusted, and level 0 fails to decode, as its number's own decode refuses it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[component(on_add = Level::give_stats)]
#[require(UnitStats)]
#[serde(transparent)]
pub struct Level(NonZeroU32);

impl Level {
    /// `None` for 0.
    pub const fn new(level: u32) -> Option<Self> {
        match NonZeroU32::new(level) {
            Some(level) => Some(Self(level)),
            None => None,
        }
    }

    pub const fn get(self) -> u32 {
        self.0.get()
    }

    /// The observer that sets a unit's level as progression raises it, a rider's in its container
    /// too, which a container's weapon may give experience.
    pub(crate) fn raise(
        raised: On<'_, '_, LevelRaised>,
        mut levels: Query<'_, '_, &mut Self, (Allow<Unpredicted>, Allow<Disabled>)>,
    ) {
        let mut level = levels
            .get_mut(raised.entity)
            .expect("a unit whose level rises has one");
        let to = Self(raised.level);
        debug_assert!(to > *level, "a level only rises");
        *level = to;
    }

    /// The hook that gives a unit its stats as its first refresh derives them, of its type at its
    /// level with no modifiers, so a reader in the stage it spawns in finds them. A restore puts
    /// untrusted values in, and a client may receive the level before the type: each keeps the
    /// empty stats, which the refresh after it derives, as it does those of every new unit.
    fn give_stats(mut world: DeferredWorld<'_>, context: HookContext) {
        if world.contains_resource::<Restoring>() {
            return;
        }
        let entity = context.entity;
        let (Some(book), Some(&unit_type)) = (
            world.get_resource::<StatBook>(),
            world.get::<UnitType>(entity),
        ) else {
            return;
        };
        let level = world
            .get::<Self>(entity)
            .expect("the hook's own component")
            .get();
        let stats = UnitStats::new(book.base_values(unit_type, level));
        *world
            .get_mut::<UnitStats>(entity)
            .expect("a level requires its stats") = stats;
    }
}

impl Default for Level {
    fn default() -> Self {
        Self(NonZeroU32::MIN)
    }
}

impl From<Level> for NonZeroU32 {
    fn from(level: Level) -> Self {
        level.0
    }
}

impl SimComponent for Level {
    const NAME: &'static str = "stats.level";
    type Host = UnitEntity;

    // Its decode keeps it at 1 or more, and a stat grows with any level.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for Level {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_rises_on_a_unit_out_of_the_world_too() {
        // A rider is disabled while it rides, and its level rises from 1 to 3 all the same.
        let mut world = World::new();
        world.add_observer(Level::raise);
        let rider = world.spawn((Level::default(), Disabled)).id();
        let level = NonZeroU32::new(3).unwrap();
        world.trigger(LevelRaised {
            entity: rider,
            level,
        });
        assert_eq!(world.get::<Level>(rider), Some(&Level(level)));
    }
}
