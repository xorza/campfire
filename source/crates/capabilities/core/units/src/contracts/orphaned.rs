use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::SimComponent;
use campfire_states::{NotSent, Replication};
use campfire_values::{EngineTag, TagProperties};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::kind::unit_entity::UnitEntity;

/// Marks a unit whose maker died or left while it was tethered to it as an orphan, as Zero Hour's
/// mine finds its producer gone (04-capabilities/actions.md, A tie names its end). It comes as its
/// tie ends and never goes. State of the server's.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Orphaned;

impl Orphaned {
    /// The engine tag of an orphan, which its status tags hold beside the mark.
    pub const TAG: EngineTag = EngineTag::new(2, "orphaned", TagProperties::NONE);
}

impl SimComponent for Orphaned {
    const NAME: &'static str = "units.orphaned";
    type Host = UnitEntity;

    // A mark, which holds nothing.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for Orphaned {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
