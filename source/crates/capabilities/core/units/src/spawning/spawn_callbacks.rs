use bevy_ecs::entity::Entity;
use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_declarations::{CallbackTable, Callbacks};
use campfire_sim::Capability;

/// What a capability above the core does to the units of a batch the mode's spawner spawned, in
/// the order they spawned, once the parts of each are on it, in the capabilities' order: stats'
/// passive of each one's type, navigation's room for the boxes.
pub(crate) type SpawnCallback = fn(&mut World, &[Entity]);

/// The spawn callbacks of the capabilities above the core, by capability: each declares its own, so
/// the spawner names none, and a match runs only its capabilities' (02-engine-core.md, Spawn
/// reactions run on the spawner's path). Not state.
#[derive(Resource, Debug, Default)]
pub struct SpawnCallbacks(CallbackTable<SpawnCallback, { Capability::ALL.len() }>);

impl Callbacks for SpawnCallbacks {
    type Key = Capability;
    type Callback = SpawnCallback;

    fn capability(capability: Capability) -> Option<Capability> {
        Some(capability)
    }

    fn register(&mut self, capability: Capability, hook: SpawnCallback) {
        self.0.register(capability as usize, hook);
    }
}

impl SpawnCallbacks {
    /// Runs each capability's hook once over the units of `entities`, a batch the mode's spawner
    /// spawned, in the capabilities' order.
    pub fn run(world: &mut World, entities: &[Entity]) {
        let hooks = world.resource::<Self>().0;
        for hook in hooks.iter() {
            hook(world, entities);
        }
    }
}
