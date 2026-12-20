use bevy_ecs::world::World;
use campfire_script::{Effect, EffectKind, Frame};
use campfire_sim::{SimWorld, StableId};
use campfire_units::Owner;

use crate::stance_id::StanceId;
use crate::unit_stance::UnitStance;

/// A stance a call gave a unit (04-capabilities/control.md, A unit may hold a stance).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StanceEffect {
    pub(crate) unit: StableId,
    pub(crate) id: StanceId,
}

/// The unit's stance holds while it keeps the owner it has as the stance applies; a unit gone
/// takes none.
impl Effect for StanceEffect {
    const KIND: EffectKind = EffectKind::Change;

    fn apply(self, world: &mut World, _: &mut Frame) {
        let Some(entity) = world.entity_of(self.unit) else {
            return;
        };
        let owner = world.get::<Owner>(entity).map(|owner| owner.player_slot());
        world
            .entity_mut(entity)
            .insert(UnitStance { id: self.id, owner });
    }
}
