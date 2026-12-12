use bevy_ecs::entity::Entity;
use bevy_ecs::resource::Resource;
use campfire_declarations::{Role, Scratch};

/// The units this tick's strikes fired from, in their order, whose record the server then writes
/// on each of a stealth (04-capabilities/vision.md, A break comes by a contract). Not state: the record takes it
/// in the strikes' set.
#[derive(Resource, Debug, Default)]
pub(crate) struct FiredUnits(Vec<Entity>);

impl FiredUnits {
    pub(crate) fn push(&mut self, unit: Entity) {
        self.0.push(unit);
    }

    /// Takes the units, as the record visits them.
    pub(crate) fn drain(&mut self) -> impl Iterator<Item = Entity> + '_ {
        self.0.drain(..)
    }
}

/// The server's strikes fire, so a predicting client holds none.
impl Scratch for FiredUnits {
    fn installed(role: &Role) -> Option<Self> {
        role.computes_state().then(Self::default)
    }

    fn is_clear(&self) -> bool {
        self.0.is_empty()
    }
}
