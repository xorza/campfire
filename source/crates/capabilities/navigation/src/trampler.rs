use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnce};
use campfire_units::UnitEntity;
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::crush_data::CrushData;
use crate::trampled::Trampled;

/// Marks a unit that walks through each trampled static body: a crusher, in a match that holds a
/// trampled type (04-capabilities/navigation.md, A trampler is a crusher;
/// 04-capabilities/navigation.md, A trampler is a kind of walker).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub struct Trampler;

impl Trampler {
    /// The unit types of a `crush` section, when a type is trampled; none in a match of no
    /// trampled type. It reads the section, not the crush's book, as a walker's kind waits on no
    /// action.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let trampled = cx.book::<ById<UnitType, Trampled>>()?;
        let mut book = ByIdBuilder::default();
        if !trampled.is_empty() {
            for unit in cx.standing() {
                if unit.data.section::<CrushData>().is_some() {
                    book.set(unit.unit_type, Self);
                }
            }
        }
        Ok(book.build())
    }
}

impl PerId<UnitType> for Trampler {
    const SCRIPTS_ONLY: bool = false;
}

impl SimComponent for Trampler {
    const NAME: &'static str = "navigation.trampler";
    type Host = UnitEntity;

    // A unit of a crusher's type, in a match of a trampled type.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let book = world.get_resource::<ById<UnitType, Self>>();
        let typed = world.get::<UnitType>(entity);
        typed.is_some_and(|&unit_type| book.is_some_and(|book| book.get(unit_type).is_some()))
    }
}

impl Replication for Trampler {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnce;
}
