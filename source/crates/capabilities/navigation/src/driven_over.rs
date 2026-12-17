use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_declarations::ById;
use campfire_sim::{SimComponent, StableId};
use campfire_states::{Replication, SentOnChange};
use campfire_units::UnitEntity;
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::crush_spec::CrushSpec;

/// The unit a crusher drives over: of those its crush selects that its body overlaps while it
/// walks, the nearest, then of the lower stable id, none else, as `PhysicsBehavior` keeps its
/// current overlap for its draw (04-capabilities/navigation.md, A crusher's overlap is a part).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrivenOver(pub Option<StableId>);

impl SimComponent for DrivenOver {
    const NAME: &'static str = "navigation.driven_over";
    type Host = UnitEntity;

    // A unit of a crusher's type.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let book = world.get_resource::<ById<UnitType, CrushSpec>>();
        let typed = world.get::<UnitType>(entity);
        typed.is_some_and(|&unit_type| book.is_some_and(|book| book.get(unit_type).is_some()))
    }
}

impl Replication for DrivenOver {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnChange;
}
