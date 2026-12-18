use bevy::ecs::resource::Resource;
use campfire_actions::ActionTarget;
use campfire_capabilities::{Directive, Order};
use campfire_math::Vec3;
use campfire_orders::{GuardTargets, OrdersDirective};
use campfire_players::OrderUnits;
use campfire_production::{ProductionDirective, RallyTarget};
use campfire_sim::StableId;
use campfire_units::GroundPoint;
use campfire_values::ActionId;

use crate::orders::cast_takes::CastTakes;
use crate::selection::Selection;

/// The command whose target the player picks, from a button of the command panel, by the next
/// left click (02-engine-core.md, The panel's commands are the engine's orders;
/// 02-engine-core.md, The command panel shows casts): its variant is the kind of click it waits
/// for, so no command meets a click of the other kind. It exists while the input's mode is
/// `InputMode::Aim`.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AimedCommand {
    /// The next left click on the ground gives its point.
    Point(PointCommand),
    /// The next left click on a unit other than `unit` gives the cast of `slot` its target.
    Unit { unit: StableId, slot: u8 },
}

/// A command a point of the ground completes: an attack move, a rally or a guard of the selection,
/// the cast of a unit's slot, of its action `action`, or the player's beacon
/// (04-capabilities/control.md, Beacons).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PointCommand {
    AttackMove,
    Rally,
    Guard(GuardTargets),
    Cast {
        unit: StableId,
        slot: u8,
        action: ActionId,
    },
    Beacon,
}

impl AimedCommand {
    /// The aim of the cast of `unit`'s `slot`, whose action `action` takes `takes`; none for one
    /// that takes nothing, which orders at once.
    pub(super) const fn cast(
        unit: StableId,
        slot: u8,
        action: ActionId,
        takes: CastTakes,
    ) -> Option<Self> {
        match takes {
            CastTakes::Unit => Some(Self::Unit { unit, slot }),
            CastTakes::Point => Some(Self::Point(PointCommand::Cast { unit, slot, action })),
            CastTakes::Nothing => None,
        }
    }
}

impl PointCommand {
    /// The order of its command at the point `to` of the ground plane, `at` in the world: to the
    /// selection for an attack move, a rally or a guard, none for an empty one, to its unit for a
    /// cast, or to no unit for a beacon, its player's.
    pub(super) fn order(self, to: GroundPoint, at: Vec3, selection: &Selection) -> Option<Order> {
        let directive: Directive = match self {
            Self::AttackMove => OrdersDirective::AttackMove { to }.into(),
            Self::Guard(targets) => OrdersDirective::Guard { at: to, targets }.into(),
            Self::Rally => ProductionDirective::Rally {
                target: Some(RallyTarget::Point(to)),
            }
            .into(),
            Self::Cast { unit, slot, .. } => {
                let target = ActionTarget::Point(at);
                return Some(Order::one(unit, OrdersDirective::Slot { slot, target }));
            }
            Self::Beacon => {
                return Some(Order {
                    units: OrderUnits::NONE,
                    directive: OrdersDirective::PlaceBeacon { at: to }.into(),
                });
            }
        };
        selection.order(directive)
    }
}
