use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnInsert};
use campfire_units::UnitEntity;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// Marks a railcar that rolls, whose body is no static body until it stands
/// (04-capabilities/navigation.md, A standing railcar is a static body).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub struct Rolling;

impl SimComponent for Rolling {
    const NAME: &'static str = "navigation.rolling";
    type Host = UnitEntity;

    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for Rolling {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnInsert;
}
