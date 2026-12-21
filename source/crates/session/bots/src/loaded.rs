use campfire_actions::ActionsNamed;
use campfire_geometry::GridReach;
use campfire_math::Vec3;
use campfire_names::Filter;
use campfire_sim::StableId;
use campfire_units::{GroundPoint, OrderRefs};
use campfire_values::{ItemId, PerkId, RegionId};

/// The references of a bot's order once its start resolved the script's names: a unit by the
/// filter whose nearest unit the order takes as it is due, or by its stable id, a slot by its action's name, a location
/// by its point, a build's place also by the search the order makes as it is due, an item type by
/// its id, a carried stack by its item type's id, whose first stack the order takes as it is
/// due, and a perk and a region by its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Loaded;

impl OrderRefs for Loaded {
    type Unit = LoadedUnit;
    type Rider = StableId;
    type Slot = ActionName;
    type Ground = GroundPoint;
    type Place = LoadedPlace;
    type Point = Vec3;
    type Item = ItemId;
    type Carried = ItemId;
    type Perk = PerkId;
    type Region = RegionId;
}

/// A unit as a bot's start resolved it: the filter whose nearest unit the order takes as it is
/// due, or the unit of a stable id, which the order takes as it is due when it would take it as the
/// nearest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LoadedUnit {
    Nearest(Filter),
    Id(StableId),
}

/// A build's place as a bot's start resolved it: the point; or the search round a point that the
/// order makes as it is due.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LoadedPlace {
    At(GroundPoint),
    Near { near: GroundPoint, reach: GridReach },
}

/// An action's name as a bot's start resolved it: the actions of that name, one for each package
/// that names one so, as the match's action book holds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ActionName(pub(crate) ActionsNamed);
