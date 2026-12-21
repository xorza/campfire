use campfire_actions::ActionSlots;
use campfire_common::DeclaredName;
use campfire_declarations::ServerForm;
use campfire_geometry::GridReach;
use campfire_math::{Num, Vec3};
use campfire_production::{BuildPlaces, PlaceSearch};
use campfire_script::{ApiError, View};
use campfire_sim::StableId;
use campfire_units::{GroundPoint, Ids, OrderRefs, RefMap};
use campfire_values::{ActionId, ItemId, Named, PackageIndex, PerkId, RegionId};

use crate::order::location::{GroundLocation, Location, NearLocation};
use crate::order::named_refs::NamedRefs;
use crate::order::queued_place::QueuedPlace;
use crate::order::rider_ref::RiderRef;
use crate::order::unit_ref::UnitRef;

/// The references of a mode's order as its call queues it: those of a command, but a slot by the
/// action it holds, as each of the units may hold it in a slot of its own, and a build's place by
/// its point or its search, which each builder runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct QueuedRefs;

impl OrderRefs for QueuedRefs {
    type Unit = StableId;
    type Rider = StableId;
    type Slot = ActionId;
    type Ground = GroundPoint;
    type Place = QueuedPlace;
    type Point = Vec3;
    type Item = ItemId;
    type Carried = u8;
    type Perk = PerkId;
    type Region = RegionId;
}

/// Gives each reference of a mode's order its id as the call reads it: a unit and a rider by the
/// stable id it names, a slot by its action, of the package `package` that names the script, a
/// location by its point, within the bounds of the map `view` read, a build's place by its point
/// or its search, and a region by its marker's name; a filter, a marker, an item and a perk it
/// refuses, as each needs a unit or a book to resolve by (04-capabilities/control.md, A mode orders
/// units as their owner does). It notes whether the order searches a place, which only its units
/// may run.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ModeRefs<'v> {
    pub(crate) view: &'v View,
    pub(crate) package: PackageIndex,
    pub(crate) searches: bool,
}

/// Gives each reference of a queued order as the unit `unit` takes it: its slot the first of
/// `slots` that holds the action, a build's place by its point, or the nearest of its search where
/// the build of that slot passes its placement, as `places` finds it; every other as it is.
#[derive(Debug)]
pub(crate) struct UnitRefs<'s, 'w, 'p> {
    pub(crate) unit: StableId,
    pub(crate) slots: Option<&'s ActionSlots>,
    /// The places of builds, when the order searches one.
    pub(crate) places: Option<&'s BuildPlaces<'w, 'p, ServerForm>>,
    /// The action slot it gave, when the order names one.
    pub(crate) action_slot: Option<u8>,
}

/// Why a unit takes no queued order: it holds the order's action in no slot, or no point of its
/// build's search passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Untaken;

impl ModeRefs<'_> {
    fn id(unit: UnitRef) -> Result<StableId, ApiError> {
        match unit {
            UnitRef::Id { id } => Ok(id),
            UnitRef::Nearest(_) => Err(ApiError::NotAModeDirective),
        }
    }
}

impl RefMap<NamedRefs, QueuedRefs> for ModeRefs<'_> {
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

    fn slot(&mut self, action: DeclaredName) -> Result<ActionId, ApiError> {
        let named = (self.package, action.as_str());
        let found = self.view.names().named(named);
        found.ok_or(ApiError::Unknown(ActionId::NAMES))
    }

    fn ground(&mut self, ground: Location) -> Result<GroundPoint, ApiError> {
        Ok(GroundPoint::under(self.point(ground)?))
    }

    fn place(&mut self, place: GroundLocation, _: Num) -> Result<QueuedPlace, ApiError> {
        match place {
            GroundLocation::At(at) => Ok(QueuedPlace::At(self.ground(at)?)),
            GroundLocation::Near(NearLocation { near, gap, steps }) => {
                let reach = GridReach::new(gap, steps).map_err(|_| ApiError::SearchReach)?;
                self.searches = true;
                Ok(QueuedPlace::Near {
                    near: self.ground(near)?,
                    reach,
                })
            }
        }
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

impl RefMap<QueuedRefs, Ids> for UnitRefs<'_, '_, '_> {
    type Error = Untaken;

    fn unit(&mut self, unit: StableId) -> Result<StableId, Untaken> {
        Ok(unit)
    }

    fn attack(&mut self, unit: StableId) -> Result<StableId, Untaken> {
        Ok(unit)
    }

    fn forced(&mut self, unit: StableId) -> Result<StableId, Untaken> {
        Ok(unit)
    }

    fn aimed(&mut self, unit: StableId) -> Result<StableId, Untaken> {
        Ok(unit)
    }

    fn used(&mut self, unit: StableId) -> Result<StableId, Untaken> {
        Ok(unit)
    }

    fn entered(&mut self, unit: StableId) -> Result<StableId, Untaken> {
        Ok(unit)
    }

    fn rider(&mut self, rider: StableId) -> Result<StableId, Untaken> {
        Ok(rider)
    }

    fn repaired(&mut self, unit: StableId) -> Result<StableId, Untaken> {
        Ok(unit)
    }

    fn docked(&mut self, unit: StableId) -> Result<StableId, Untaken> {
        Ok(unit)
    }

    fn shop(&mut self, unit: StableId) -> Result<StableId, Untaken> {
        Ok(unit)
    }

    fn site(&mut self, unit: StableId) -> Result<StableId, Untaken> {
        Ok(unit)
    }

    fn slot(&mut self, action: ActionId) -> Result<u8, Untaken> {
        let held = self.slots.and_then(|slots| slots.slot_of(action));
        let slot = held.ok_or(Untaken)?;
        self.action_slot = Some(slot);
        Ok(slot)
    }

    fn ground(&mut self, ground: GroundPoint) -> Result<GroundPoint, Untaken> {
        Ok(ground)
    }

    fn place(&mut self, place: QueuedPlace, angle: Num) -> Result<GroundPoint, Untaken> {
        let (near, reach) = match place {
            QueuedPlace::At(at) => return Ok(at),
            QueuedPlace::Near { near, reach } => (near, reach),
        };
        let slot = self.action_slot.ok_or(Untaken)?;
        let search = PlaceSearch {
            builder: self.unit,
            slot,
            near,
            reach,
            angle,
        };
        let places = self
            .places
            .expect("an order that searches a place reads the places");
        places.nearest(search).ok_or(Untaken)
    }

    fn point(&mut self, point: Vec3) -> Result<Vec3, Untaken> {
        Ok(point)
    }

    fn item(&mut self, item: ItemId) -> Result<ItemId, Untaken> {
        Ok(item)
    }

    fn carried(&mut self, carried: u8) -> Result<u8, Untaken> {
        Ok(carried)
    }

    fn perk(&mut self, perk: PerkId) -> Result<PerkId, Untaken> {
        Ok(perk)
    }

    fn region(&mut self, region: RegionId) -> Result<RegionId, Untaken> {
        Ok(region)
    }
}
