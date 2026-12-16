use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::{SimComponent, StableId};
use campfire_states::{Replication, SentPredicted};
use campfire_units::UnitEntity;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// The airfield a flier was ordered to dock at to heal, none for none: a jet goes home to it, and
/// any other flier flies there, lands about it and heals until whole or another order, as Zero
/// Hour's `privateGetRepaired` lands an aircraft at an airfield (04-capabilities/airfields.md, A
/// hurt aircraft lands at its airfield to heal).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FieldDock(Option<StableId>);

impl FieldDock {
    /// Docked at no airfield.
    pub const NONE: Self = Self(None);

    /// Docked at the airfield `field`.
    pub(crate) const fn at(field: StableId) -> Self {
        Self(Some(field))
    }

    /// The airfield it docks at, none for none.
    pub const fn get(self) -> Option<StableId> {
        self.0
    }
}

impl SimComponent for FieldDock {
    const NAME: &'static str = "airfields.field_dock";
    type Host = UnitEntity;

    // Any airfield, as one that is gone ends the dock as it is read.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for FieldDock {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}
