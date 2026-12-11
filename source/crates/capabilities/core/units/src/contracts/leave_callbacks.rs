use bevy_ecs::entity::Entity;
use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_declarations::{CallbackTable, Callbacks};
use campfire_sim::Capability;
use campfire_values::Allegiance;

/// Why a unit stops standing for its player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaveCause {
    /// It leaves the match for good, after a death or with none: its despawn follows in the same
    /// call.
    Match,
    /// Its owner changes to the side `to`: it still holds the owner it leaves, and the write
    /// follows in the same call.
    Owner(Allegiance),
}

/// What a capability above the core does to the units of a batch as they leave, while each holds
/// every part: one already gone holds none.
pub(crate) type LeaveCallback = fn(&mut World, &[Entity], LeaveCause);

/// The leave callbacks of the capabilities above the core, by capability: each declares its own,
/// so what removes a unit names none, and a match runs only its capabilities' (02-engine-core.md,
/// A removal runs its callbacks on the remover's path). Not state.
#[derive(Resource, Debug, Default)]
pub struct LeaveCallbacks(CallbackTable<LeaveCallback, { Capability::ALL.len() }>);

impl Callbacks for LeaveCallbacks {
    type Key = Capability;
    type Callback = LeaveCallback;

    fn capability(capability: Capability) -> Option<Capability> {
        Some(capability)
    }

    fn register(&mut self, capability: Capability, callback: LeaveCallback) {
        self.0.register(capability as usize, callback);
    }
}

impl LeaveCallbacks {
    /// Runs each capability's callback on `entities`, which leave by `cause`, in the capabilities'
    /// order, each once for the batch; none for no entity.
    pub(crate) fn run(world: &mut World, entities: &[Entity], cause: LeaveCause) {
        if entities.is_empty() {
            return;
        }
        let callbacks = world.resource::<Self>().0;
        for callback in callbacks.iter() {
            callback(world, entities, cause);
        }
    }
}
