use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnce};
use campfire_units::{BodyForm, MoveStep, UnitEntity};
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::error::NavigationDataError;
use crate::trampled_unit_data::TrampledUnitData;

/// Marks a unit whose static body each trampler walks through, of a type of `trampled = true`
/// (04-capabilities/navigation.md, A type's static body may be trampled).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub struct Trampled;

impl Trampled {
    /// The unit types of `trampled = true`; an error for one of no body or one that walks, as only
    /// a static body is trampled.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let bodies = cx.book::<ById<UnitType, BodyForm>>()?;
        let steps = cx.book::<ById<UnitType, MoveStep>>()?;
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            if unit.data.section::<TrampledUnitData>().is_none() {
                continue;
            }
            let bodied = bodies.get(unit.unit_type).is_some();
            if !bodied || steps.get(unit.unit_type).is_some() {
                return Err(unit.at().rule(NavigationDataError::TrampledNotStatic));
            }
            book.set(unit.unit_type, Self);
        }
        Ok(book.build())
    }
}

impl PerId<UnitType> for Trampled {
    const SCRIPTS_ONLY: bool = false;
}

impl SimComponent for Trampled {
    const NAME: &'static str = "navigation.trampled";
    type Host = UnitEntity;

    // A unit of a type of `trampled = true`.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let book = world.get_resource::<ById<UnitType, Self>>();
        let typed = world.get::<UnitType>(entity);
        typed.is_some_and(|&unit_type| book.is_some_and(|book| book.get(unit_type).is_some()))
    }
}

impl Replication for Trampled {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnce;
}
