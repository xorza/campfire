use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnce};
use campfire_units::{MoveStep, Surface, Surfaces, UnitEntity};
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::error::NavigationDataError;
use crate::unit_navigation_data::UnitNavigationData;

/// The surfaces a unit that walks moves on, of a type whose `navigation` names others than the
/// mode's first alone (04-capabilities/navigation.md, A walker moves on its surfaces).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub struct Footing(pub Surfaces);

impl Footing {
    /// The surfaces a unit of `footing` walks on: the mode's first alone for one of none.
    pub const fn surfaces(footing: Option<&Self>) -> Surfaces {
        match footing {
            Some(footing) => footing.0,
            None => Surfaces::FIRST,
        }
    }

    /// The surfaces of each unit type that walks and names others than the mode's first alone;
    /// an error for a surface the mode does not declare, or for surfaces on a type that does not
    /// walk.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let steps = cx.book::<ById<UnitType, MoveStep>>()?;
        let names = cx.names_if::<Surface>()?;
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let named = unit.data.section::<UnitNavigationData>();
            let Some(list) = named.and_then(|data| data.surfaces.as_ref()) else {
                continue;
            };
            if steps.get(unit.unit_type).is_none() {
                return Err(unit.at().rule(NavigationDataError::SurfacesStand));
            }
            let mut surfaces = Surfaces::NONE;
            for name in list {
                let surface = names.and_then(|names| names.named(name.as_str()));
                let unknown = || NavigationDataError::UnknownSurface(name.clone());
                surfaces = surfaces.with(surface.ok_or_else(|| unit.at().rule(unknown()))?);
            }
            if surfaces != Surfaces::FIRST {
                book.set(unit.unit_type, Self(surfaces));
            }
        }
        Ok(book.build())
    }
}

impl PerId<UnitType> for Footing {
    const SCRIPTS_ONLY: bool = false;
}

impl SimComponent for Footing {
    const NAME: &'static str = "navigation.footing";
    type Host = UnitEntity;

    // A unit of a type of these surfaces.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let book = world.get_resource::<ById<UnitType, Self>>();
        let typed = world.get::<UnitType>(entity);
        typed.is_some_and(|&unit_type| book.and_then(|book| book.get(unit_type)) == Some(self))
    }
}

impl Replication for Footing {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnce;
}
