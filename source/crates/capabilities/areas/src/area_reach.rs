use bevy_ecs::system::{Res, SystemParam};
use campfire_declarations::ById;
use campfire_math::Distance;
use campfire_values::UnitType;

use crate::area_spec::AreaSpec;

/// How far each area unit reaches, as its type's spec gives it, for a reader outside the sim, as
/// the client draws it.
#[derive(SystemParam, Debug)]
pub struct AreaReach<'w> {
    specs: Res<'w, ById<UnitType, AreaSpec>>,
}

impl AreaReach<'_> {
    /// The radius an area of `unit_type` reaches; none for a type that is no area's.
    pub fn radius(&self, unit_type: UnitType) -> Option<Distance> {
        Some(self.specs.get(unit_type)?.radius)
    }
}
