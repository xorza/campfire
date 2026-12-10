use bevy_ecs::bundle::{Bundle, NoBundleEffect};
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_declarations::MatchFacts;

use crate::kind::unit_entity::body_unit::BodyUnit;
use crate::spawning::spawn_at::SpawnAt;
use crate::spawning::spawn_callbacks::SpawnCallbacks;

/// How the match spawns the units of a type that stands, each owned by a player or none: each
/// whole, with the parts the caller gives and the parts the modules declare, then the spawn
/// callbacks of the match's capabilities over the batch, a type's passive among them. The mode,
/// a capability that spawns a typed unit, such as production, and a test call it. Only a match
/// that computes its state spawns, as a client receives its units from the server; the load
/// checks that each spawn of the packages names a type that stands, and a script's spawn is
/// checked as its call is.
#[derive(Debug)]
pub struct Spawner;

/// The units one call of `Spawner::spawn_all` spawns: each stands whole before a capability
/// reacts to any, and its closure's end runs the callbacks, so every unit of a batch gets them
/// (02-engine-core.md, Spawn reactions run on the spawner's path).
#[derive(Debug)]
pub struct SpawnBatch<'w> {
    world: &'w mut World,
    spawned: Vec<Entity>,
}

impl SpawnBatch<'_> {
    /// Spawns `at` with `parts`, facing its angle, and the parts the modules declare for a unit,
    /// but those of `parts`, in one move; its callbacks run as the batch ends.
    pub fn unit(&mut self, at: SpawnAt, parts: impl Bundle<Effect: NoBundleEffect>) -> Entity {
        let entity = at.spawn(self.world, BodyUnit, parts);
        self.spawned.push(entity);
        entity
    }

    /// The world the batch spawns in, as its units take their ids of it.
    pub const fn world(&mut self) -> &mut World {
        self.world
    }
}

impl Spawner {
    /// Runs `fill`, which spawns a batch's units, then each capability's spawn callback once over
    /// them, in the order they spawned: a map's placed units, of which each body that stands
    /// then costs one update of what tracks them, not one a body.
    pub fn spawn_all<R>(world: &mut World, fill: impl FnOnce(&mut SpawnBatch<'_>) -> R) -> R {
        debug_assert!(
            world.resource::<MatchFacts>().role.computes_state(),
            "only a match that computes its state spawns a unit"
        );
        let mut batch = SpawnBatch {
            world,
            spawned: Vec::new(),
        };
        let filled = fill(&mut batch);
        let SpawnBatch { world, spawned } = batch;
        SpawnCallbacks::run(world, &spawned);
        filled
    }

    /// Spawns `at` in `world` with `parts`, a batch of one, which holds no list of its own.
    pub fn spawn(
        world: &mut World,
        at: SpawnAt,
        parts: impl Bundle<Effect: NoBundleEffect>,
    ) -> Entity {
        debug_assert!(
            world.resource::<MatchFacts>().role.computes_state(),
            "only a match that computes its state spawns a unit"
        );
        Self::place(world, at, parts)
    }

    fn place(world: &mut World, at: SpawnAt, parts: impl Bundle<Effect: NoBundleEffect>) -> Entity {
        let entity = at.spawn(world, BodyUnit, parts);
        SpawnCallbacks::run(world, &[entity]);
        entity
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use bevy_ecs::bundle::{Bundle, NoBundleEffect};
    use bevy_ecs::entity::Entity;
    use bevy_ecs::world::World;

    use crate::spawning::spawn_at::SpawnAt;
    use crate::spawning::spawner::Spawner;

    impl Spawner {
        /// Spawns as `spawn` does, on a client's match too, as a test sets one up with the units
        /// the server would send.
        pub fn place_any(
            world: &mut World,
            at: SpawnAt,
            parts: impl Bundle<Effect: NoBundleEffect>,
        ) -> Entity {
            Self::place(world, at, parts)
        }
    }
}
