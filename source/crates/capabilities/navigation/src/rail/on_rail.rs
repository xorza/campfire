use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_declarations::ById;
use campfire_sim::{SimComponent, StableId};
use campfire_states::{Replication, SentOnce};
use campfire_units::UnitEntity;
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::rail::rail_book::RailBook;
use crate::rail::railcar_spec::RailcarSpec;

/// The rail line a railcar runs on, by its place in the map's list, the engine it was placed
/// behind, by stable id, its own for an engine, and its place behind it, 0 the engine's. It comes
/// with its spawn and never changes: the car pulls on only while the one a place ahead lives.
/// Public, as a client hears its car's wheels pass its rail's points
/// (04-capabilities/navigation.md, A railcar's run is public).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub struct OnRail {
    pub(crate) rail: u32,
    pub(crate) engine: StableId,
    pub(crate) place: u32,
}

impl OnRail {
    /// A railcar of the line `rail`, `place` places behind `engine`.
    pub const fn new(rail: u32, engine: StableId, place: u32) -> Self {
        Self {
            rail,
            engine,
            place,
        }
    }

    /// The place of its rail line in the map's list.
    pub const fn rail(self) -> u32 {
        self.rail
    }

    /// Whether it is the next behind `ahead` on one engine's line.
    pub(crate) fn follows(self, ahead: Self) -> bool {
        self.rail == ahead.rail
            && self.engine == ahead.engine
            && ahead.place.checked_add(1) == Some(self.place)
    }
}

impl SimComponent for OnRail {
    const NAME: &'static str = "navigation.on_rail";
    type Host = UnitEntity;

    fn check(&self, world: &World, entity: Entity) -> bool {
        let rails = world.resource::<RailBook>();
        let specs = world.resource::<ById<UnitType, RailcarSpec>>();
        let unit_type = world.get::<UnitType>(entity);
        let railcar = unit_type.is_some_and(|&unit_type| specs.get(unit_type).is_some());
        railcar && rails.line(self.rail).is_some()
    }
}

impl Replication for OnRail {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnce;
}
