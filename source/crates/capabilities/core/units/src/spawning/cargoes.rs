use bevy_ecs::resource::Resource;
use campfire_declarations::{Role, Scratch};
use campfire_sim::StableId;
use campfire_values::UnitType;

/// The riders of the containers that spawn this tick, which a spawn's `inside` gives
/// (04-capabilities/interaction.md, A parachute is a flying container): each taken by its container
/// as it spawns, at once after the push. Not state: none is left as the tick ends.
#[derive(Resource, Debug, Default)]
pub struct Cargoes(Vec<Cargo>);

/// A rider a container spawns with inside it: the container's id, and the rider's id and type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cargo {
    pub container: StableId,
    pub rider: StableId,
    pub unit_type: UnitType,
}

impl Cargoes {
    pub fn push(&mut self, cargo: Cargo) {
        self.0.push(cargo);
    }

    /// The rider of the container `container` as it spawns, out of the list; none for a container
    /// of no spawn's `inside`.
    pub fn take(&mut self, container: StableId) -> Option<Cargo> {
        let at = self
            .0
            .iter()
            .position(|cargo| cargo.container == container)?;
        Some(self.0.swap_remove(at))
    }
}

impl Scratch for Cargoes {
    fn installed(_: &Role) -> Option<Self> {
        Some(Self::default())
    }

    fn is_clear(&self) -> bool {
        self.0.is_empty()
    }
}
