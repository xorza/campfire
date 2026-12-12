use bevy_ecs::entity::Entity;
use bevy_ecs::resource::Resource;
use campfire_actions::AttackAim;
use campfire_declarations::{Role, Scratch};
use campfire_values::ActionId;

/// The units this tick's strikes fired from, each with its weapon and what it fired at, in their
/// order, whose record the server then writes on each of a stealth (04-capabilities/vision.md, A
/// break comes by a contract), whose target gains it sets (projectiles-that-can-be-shot.md, An
/// attacker may gain by its target's tags), and whose calls for help and assists' shots it takes
/// (projectiles-that-can-be-shot.md, An attack may ask for help). Not state: the record takes it
/// in the strikes' set.
#[derive(Resource, Debug, Default)]
pub(crate) struct FiredUnits(Vec<FiredUnit>);

/// A unit that fired, the weapon it fired, and what it fired at.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FiredUnit {
    pub(crate) unit: Entity,
    pub(crate) action: ActionId,
    pub(crate) target: AttackAim,
}

impl FiredUnits {
    pub(crate) fn push(&mut self, fired: FiredUnit) {
        self.0.push(fired);
    }

    /// The units, in their order, as the gains and the calls read them before the record takes
    /// them.
    pub(crate) fn iter(&self) -> impl ExactSizeIterator<Item = &FiredUnit> {
        self.0.iter()
    }

    /// Takes the units, as the record visits them.
    pub(crate) fn drain(&mut self) -> impl Iterator<Item = FiredUnit> + '_ {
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
