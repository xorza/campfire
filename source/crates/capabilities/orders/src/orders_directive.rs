use campfire_actions::ActionTarget;
use campfire_players::CapabilityDirective;
use campfire_sim::Capability;
use campfire_units::{BuildTarget, Ids, OrderRefs, RefMap, SerdeRefs};
use serde::{Deserialize, Serialize};

use crate::guard::GuardTargets;

/// What an order of `orders` tells each of its units to do, as the unit's own order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", bound = "R: SerdeRefs")]
pub enum OrdersDirective<R: OrderRefs = Ids> {
    /// Walk to a point on the ground plane; a group keeps its shape on a move away from it.
    Move { to: R::Ground },
    /// Attack an enemy until it dies or another order comes.
    Attack { target: R::Unit },
    /// Start the action in `slot` at `target`: a cast, a train, or a gather.
    Slot {
        slot: R::Slot,
        target: ActionTarget<R>,
    },
    /// Build with the build in `slot` at `target`.
    Build {
        slot: R::Slot,
        target: BuildTarget<R>,
    },
    /// End what is under way, drop the target and the destination, and stand.
    Stop,
    /// Use the object `target` with the use slot: its action runs from that slot.
    Use { target: R::Unit },
    /// Enter the container `target` with the use slot: its entry runs from that slot
    /// (04-capabilities/interaction.md, An entry is an action of the container's).
    Enter { target: R::Unit },
    /// Let `rider` out of the container the order's unit is, after the riders before it
    /// (04-capabilities/interaction.md, A rider leaves at a free cell by the container).
    Exit { rider: R::Rider },
    /// Let every rider out of the container the order's unit is, in their order.
    Evacuate,
    /// Walk to a point on the ground plane as a move does, attacking each enemy the scan finds on
    /// the way, then walking on (04-capabilities/control.md, An army attack-moves).
    AttackMove { to: R::Ground },
    /// Attack a unit of any team but its own until it dies or another order comes, as an enemy
    /// (04-capabilities/combat.md, A forced attack regards its target as an enemy).
    ForceAttack { target: R::Unit },
    /// Attack a point on the ground plane until another order comes (04-capabilities/combat.md, An
    /// aim at the ground holds until another order).
    AttackGround { at: R::Ground },
    /// Append a point on the ground plane to the path of a unit on a move, or else move to it
    /// (04-capabilities/control.md, A waypoint appends a move).
    Waypoint { to: R::Ground },
    /// Step each unit away from the center of the order's units (04-capabilities/control.md,
    /// Scatter steps each unit away from the group's center).
    Scatter,
    /// Break the formation the order's units hold, or else make them one
    /// (04-capabilities/control.md, A formation is a part of its units).
    Formation,
    /// Keep the point `at` on the ground plane until another order, taking `targets` round it
    /// (04-capabilities/control.md, A guard is a standing order at a point).
    Guard {
        at: R::Ground,
        targets: GuardTargets,
    },
    /// Walk to the middle of a region of the map and guard it, taking what lies within it
    /// (04-capabilities/control.md, A guard or a hunt may keep to a region).
    GuardRegion {
        region: R::Region,
        targets: GuardTargets,
    },
    /// Seek the nearest enemy within a region of the map and attack it, again after each, until it
    /// holds none or another order (04-capabilities/control.md, A guard or a hunt may keep to a
    /// region).
    HuntRegion { region: R::Region },
    /// Repair the unit `target`, as the unit's repair does (04-capabilities/production.md, Repair
    /// is a builder's own).
    Repair { target: R::Unit },
    /// Dock at the dock `target`, which mends the unit (04-capabilities/production.md, A dock mends
    /// one unit at a time).
    Dock { target: R::Unit },
    /// Place its player's beacon at a point on the ground plane, whatever units the order names
    /// (04-capabilities/control.md, Beacons).
    PlaceBeacon { at: R::Ground },
    /// Remove each of its units that is its player's beacon.
    RemoveBeacon,
    /// Seek the nearest enemy anywhere and attack it, again after each, until another order
    /// (04-capabilities/control.md, A hunt seeks the nearest enemy anywhere).
    Hunt,
    /// Walk about the place each of its units stands at, again at each arrival, until another order
    /// (04-capabilities/control.md, A wander may be ordered about a place).
    Wander,
}

impl Copy for OrdersDirective {}

impl CapabilityDirective for OrdersDirective {
    const CAPABILITY: Capability = Capability::Orders;
}

impl<R: OrderRefs> OrdersDirective<R> {
    /// Whether its player carries it out, whatever units its order names: a beacon's place.
    pub const fn is_players(&self) -> bool {
        matches!(self, Self::PlaceBeacon { .. })
    }

    /// Whether the server alone carries it out: a wander's walks are drawn from the server's
    /// streams, so its player's client predicts none.
    pub(crate) const fn is_servers(&self) -> bool {
        matches!(self, Self::Wander)
    }

    /// The same directive with each reference as `refs` gives it.
    pub fn map_refs<T: OrderRefs, M: RefMap<R, T>>(
        self,
        refs: &mut M,
    ) -> Result<OrdersDirective<T>, M::Error> {
        Ok(match self {
            Self::Move { to } => OrdersDirective::Move {
                to: refs.ground(to)?,
            },
            Self::Attack { target } => OrdersDirective::Attack {
                target: refs.attack(target)?,
            },
            Self::ForceAttack { target } => OrdersDirective::ForceAttack {
                target: refs.forced(target)?,
            },
            Self::AttackGround { at } => OrdersDirective::AttackGround {
                at: refs.ground(at)?,
            },
            Self::AttackMove { to } => OrdersDirective::AttackMove {
                to: refs.ground(to)?,
            },
            Self::Slot { slot, target } => OrdersDirective::Slot {
                slot: refs.slot(slot)?,
                target: target.map_refs(refs)?,
            },
            Self::Build { slot, target } => OrdersDirective::Build {
                slot: refs.slot(slot)?,
                target: target.map_refs(refs)?,
            },
            Self::Stop => OrdersDirective::Stop,
            Self::Repair { target } => OrdersDirective::Repair {
                target: refs.repaired(target)?,
            },
            Self::Dock { target } => OrdersDirective::Dock {
                target: refs.docked(target)?,
            },
            Self::Use { target } => OrdersDirective::Use {
                target: refs.used(target)?,
            },
            Self::Enter { target } => OrdersDirective::Enter {
                target: refs.entered(target)?,
            },
            Self::Exit { rider } => OrdersDirective::Exit {
                rider: refs.rider(rider)?,
            },
            Self::Evacuate => OrdersDirective::Evacuate,
            Self::Waypoint { to } => OrdersDirective::Waypoint {
                to: refs.ground(to)?,
            },
            Self::Scatter => OrdersDirective::Scatter,
            Self::Formation => OrdersDirective::Formation,
            Self::Hunt => OrdersDirective::Hunt,
            Self::Wander => OrdersDirective::Wander,
            Self::Guard { at, targets } => OrdersDirective::Guard {
                at: refs.ground(at)?,
                targets,
            },
            Self::GuardRegion { region, targets } => OrdersDirective::GuardRegion {
                region: refs.region(region)?,
                targets,
            },
            Self::HuntRegion { region } => OrdersDirective::HuntRegion {
                region: refs.region(region)?,
            },
            Self::PlaceBeacon { at } => OrdersDirective::PlaceBeacon {
                at: refs.ground(at)?,
            },
            Self::RemoveBeacon => OrdersDirective::RemoveBeacon,
        })
    }
}
