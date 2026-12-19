use campfire_common::DeclaredName;
use campfire_math::{Num, Vec3};
use campfire_script::{ApiError, View};
use campfire_sim::StableId;
use campfire_units::{GroundPoint, Ids, RefMap};
use campfire_values::{ItemId, Named, PerkId, RegionId};

use crate::order::location::{GroundLocation, Location};
use crate::order::named_refs::NamedRefs;
use crate::order::rider_ref::RiderRef;
use crate::order::unit_ref::UnitRef;

/// Gives each reference of a mode's order its id as the call reads it: a unit and a rider by the
/// stable id it names, a location by its point, within the bounds of the map `view` read, and a
/// region by its marker's name; a
/// filter, a marker, a slot, a place, an item and a perk it refuses, as each needs a unit or a
/// book to resolve by (04-capabilities/control.md, A mode orders units as their owner does).
#[derive(Debug, Clone, Copy)]
pub(crate) struct ModeRefs<'v> {
    pub(crate) view: &'v View,
}

impl ModeRefs<'_> {
    fn id(unit: UnitRef) -> Result<StableId, ApiError> {
        match unit {
            UnitRef::Id { id } => Ok(id),
            UnitRef::Nearest(_) => Err(ApiError::NotAModeDirective),
        }
    }
}

impl RefMap<NamedRefs, Ids> for ModeRefs<'_> {
    type Error = ApiError;

    fn unit(&mut self, unit: UnitRef) -> Result<StableId, ApiError> {
        Self::id(unit)
    }

    fn attack(&mut self, unit: UnitRef) -> Result<StableId, ApiError> {
        Self::id(unit)
    }

    fn forced(&mut self, unit: UnitRef) -> Result<StableId, ApiError> {
        Self::id(unit)
    }

    fn aimed(&mut self, unit: UnitRef) -> Result<StableId, ApiError> {
        Self::id(unit)
    }

    fn used(&mut self, unit: UnitRef) -> Result<StableId, ApiError> {
        Self::id(unit)
    }

    fn entered(&mut self, unit: UnitRef) -> Result<StableId, ApiError> {
        Self::id(unit)
    }

    fn rider(&mut self, rider: RiderRef) -> Result<StableId, ApiError> {
        Ok(rider.id)
    }

    fn repaired(&mut self, unit: UnitRef) -> Result<StableId, ApiError> {
        Self::id(unit)
    }

    fn docked(&mut self, unit: UnitRef) -> Result<StableId, ApiError> {
        Self::id(unit)
    }

    fn shop(&mut self, unit: UnitRef) -> Result<StableId, ApiError> {
        Self::id(unit)
    }

    fn site(&mut self, unit: UnitRef) -> Result<StableId, ApiError> {
        Self::id(unit)
    }

    fn slot(&mut self, _: DeclaredName) -> Result<u8, ApiError> {
        Err(ApiError::NotAModeDirective)
    }

    fn ground(&mut self, ground: Location) -> Result<GroundPoint, ApiError> {
        Ok(GroundPoint::under(self.point(ground)?))
    }

    fn place(&mut self, _: GroundLocation, _: Num) -> Result<GroundPoint, ApiError> {
        Err(ApiError::NotAModeDirective)
    }

    fn point(&mut self, point: Location) -> Result<Vec3, ApiError> {
        match point {
            Location::At(at) => at
                .place(self.view.metric(), self.view.bounds())
                .map_err(|_| ApiError::PastBound),
            Location::Marker(_) => Err(ApiError::NotAModeDirective),
        }
    }

    fn item(&mut self, _: DeclaredName) -> Result<ItemId, ApiError> {
        Err(ApiError::NotAModeDirective)
    }

    fn carried(&mut self, _: DeclaredName) -> Result<u8, ApiError> {
        Err(ApiError::NotAModeDirective)
    }

    fn perk(&mut self, _: DeclaredName) -> Result<PerkId, ApiError> {
        Err(ApiError::NotAModeDirective)
    }

    fn region(&mut self, region: DeclaredName) -> Result<RegionId, ApiError> {
        let found = self.view.names().named(region.as_str());
        found.ok_or(ApiError::Unknown(RegionId::NAMES))
    }
}
