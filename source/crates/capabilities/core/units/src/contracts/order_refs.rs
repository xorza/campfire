use std::fmt::Debug;

use campfire_math::{Num, Vec3};
use campfire_sim::StableId;
use campfire_values::{ItemId, PerkId, RegionId};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::map::ground_point::GroundPoint;

/// What an order's directive names a unit, a slot, a place, an item type, a stack a unit carries
/// and a perk by: its ids, `Ids`, as a command carries them, or another form while the order is not due, as a bot's script names
/// them (04-capabilities/control.md, A directive is generic over its references).
pub trait OrderRefs: Debug + Clone + Copy + PartialEq + Eq {
    type Unit: Debug + Clone + PartialEq + Eq;
    /// A rider an exit lets out, which is out of the world while it rides, so no search finds it
    /// and no sight takes it (04-capabilities/control.md, A rider is named by its id).
    type Rider: Debug + Clone + PartialEq + Eq;
    type Slot: Debug + Clone + PartialEq + Eq;
    /// A point of the ground plane.
    type Ground: Debug + Clone + PartialEq + Eq;
    /// The point of the ground plane a build places its building at.
    type Place: Debug + Clone + PartialEq + Eq;
    /// A point of the map, a height among its coordinates.
    type Point: Debug + Clone + PartialEq + Eq;
    type Item: Debug + Clone + PartialEq + Eq;
    /// A stack a unit carries.
    type Carried: Debug + Clone + PartialEq + Eq;
    /// A perk its player learns.
    type Perk: Debug + Clone + PartialEq + Eq;
    /// A region of the map.
    type Region: Debug + Clone + PartialEq + Eq;
}

/// References that serde writes and reads, which each action's serde form names as its bound.
/// The bound serde infers, `R::Unit: Deserialize<'de>`, holds a lifetime, which panics rustc
/// 1.100.0-beta.5 as it checks an action that must be `DeserializeOwned`; this one holds none.
pub trait SerdeRefs:
    OrderRefs<
        Unit: Serialize + DeserializeOwned,
        Rider: Serialize + DeserializeOwned,
        Slot: Serialize + DeserializeOwned,
        Ground: Serialize + DeserializeOwned,
        Place: Serialize + DeserializeOwned,
        Point: Serialize + DeserializeOwned,
        Item: Serialize + DeserializeOwned,
        Carried: Serialize + DeserializeOwned,
        Perk: Serialize + DeserializeOwned,
        Region: Serialize + DeserializeOwned,
    >
{
}

impl<R> SerdeRefs for R where
    R: OrderRefs<
            Unit: Serialize + DeserializeOwned,
            Rider: Serialize + DeserializeOwned,
            Slot: Serialize + DeserializeOwned,
            Ground: Serialize + DeserializeOwned,
            Place: Serialize + DeserializeOwned,
            Point: Serialize + DeserializeOwned,
            Item: Serialize + DeserializeOwned,
            Carried: Serialize + DeserializeOwned,
            Perk: Serialize + DeserializeOwned,
            Region: Serialize + DeserializeOwned,
        >
{
}

/// The references of an order as a command carries it: a unit by its stable id, a slot by its
/// place among the unit's, a place by its coordinates, an item type by its id, a carried stack
/// by its place in the unit's inventory, and a perk and a region by its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ids;

impl OrderRefs for Ids {
    type Unit = StableId;
    type Rider = StableId;
    type Slot = u8;
    type Ground = GroundPoint;
    type Place = GroundPoint;
    type Point = Vec3;
    type Item = ItemId;
    type Carried = u8;
    type Perk = PerkId;
    type Region = RegionId;
}

/// Gives the references of `To` for those of `From`, each in its turn as an action's map of
/// references reaches it, or the error that stops the map.
pub trait RefMap<From: OrderRefs, To: OrderRefs> {
    type Error;

    /// A unit its order takes when its team sees it, as a rally's.
    fn unit(&mut self, unit: From::Unit) -> Result<To::Unit, Self::Error>;

    /// The unit an attack aims at. Each reference to a unit names what the unit is to its order,
    /// so a reference that is a search finds one its order's own test takes
    /// (04-capabilities/control.md, A bot's search runs its order's own test).
    fn attack(&mut self, unit: From::Unit) -> Result<To::Unit, Self::Error>;

    /// The unit a forced attack aims at, whatever its team.
    fn forced(&mut self, unit: From::Unit) -> Result<To::Unit, Self::Error>;

    /// The unit the action in the order's slot aims at: a cast's target, or a gather's node.
    fn aimed(&mut self, unit: From::Unit) -> Result<To::Unit, Self::Error>;

    /// The object a use uses.
    fn used(&mut self, unit: From::Unit) -> Result<To::Unit, Self::Error>;

    /// The container an entry enters.
    fn entered(&mut self, unit: From::Unit) -> Result<To::Unit, Self::Error>;

    /// The rider an exit lets out.
    fn rider(&mut self, rider: From::Rider) -> Result<To::Rider, Self::Error>;

    /// The unit a repair repairs.
    fn repaired(&mut self, unit: From::Unit) -> Result<To::Unit, Self::Error>;

    /// The dock a unit docks at.
    fn docked(&mut self, unit: From::Unit) -> Result<To::Unit, Self::Error>;

    /// The shop of a buy or a sale.
    fn shop(&mut self, unit: From::Unit) -> Result<To::Unit, Self::Error>;

    /// The site the build in the order's slot goes on with.
    fn site(&mut self, unit: From::Unit) -> Result<To::Unit, Self::Error>;

    fn slot(&mut self, slot: From::Slot) -> Result<To::Slot, Self::Error>;

    fn ground(&mut self, ground: From::Ground) -> Result<To::Ground, Self::Error>;

    /// The point a build places its building at, whose box turns `angle` degrees.
    fn place(&mut self, place: From::Place, angle: Num) -> Result<To::Place, Self::Error>;

    fn point(&mut self, point: From::Point) -> Result<To::Point, Self::Error>;

    fn item(&mut self, item: From::Item) -> Result<To::Item, Self::Error>;

    fn carried(&mut self, carried: From::Carried) -> Result<To::Carried, Self::Error>;

    fn perk(&mut self, perk: From::Perk) -> Result<To::Perk, Self::Error>;

    fn region(&mut self, region: From::Region) -> Result<To::Region, Self::Error>;
}
