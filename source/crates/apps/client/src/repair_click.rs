use bevy::app::{App, Plugin, Update};
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Res, ResMut};
use campfire_airfields::FieldDocking;
use campfire_capabilities::Order;
use campfire_orders::OrdersDirective;
use campfire_production::{Docking, Repairing};
use campfire_session::PendingOrders;
use campfire_sim::{EntityIndex, StableId};

use crate::right_click::{ClickSystems, RightClick};
use crate::selection::Selection;

/// A right click on a unit a selected unit may repair, or dock at, a repair dock or an airfield
/// that heals it, orders each selected unit that may to, and takes the click (02-engine-core.md, A
/// right click repairs and docks; 04-capabilities/airfields.md, A hurt aircraft lands at its
/// airfield to heal).
#[derive(Debug)]
pub(crate) struct RepairClickPlugin;

impl Plugin for RepairClickPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, Self::repair.in_set(ClickSystems::Repair));
    }
}

impl RepairClickPlugin {
    fn repair(
        (selection, index, repairing, (docking, fields)): (
            Res<'_, Selection>,
            Res<'_, EntityIndex>,
            Repairing<'_, '_>,
            (Docking<'_, '_>, FieldDocking<'_, '_>),
        ),
        mut click: ResMut<'_, RightClick>,
        mut orders: ResMut<'_, PendingOrders>,
    ) {
        let Some(under) = click.get().and_then(|at| at.under) else {
            return;
        };
        let target = under.id;
        let mends = |unit| {
            let entity = index.get(unit)?;
            if repairing.aim(entity, target).is_some() {
                Some(OrdersDirective::Repair { target })
            } else {
                let docks = docking.aim(entity, target).is_some() || fields.aim(entity, target);
                docks.then_some(OrdersDirective::Dock { target })
            }
        };
        let mended = Self::mends(selection.get(), mends);
        if mended.is_empty() {
            return;
        }
        click.take();
        for order in mended {
            orders.push(order);
        }
    }

    /// The orders a right click gives `selection`: each selected unit's that `mends` gives it,
    /// a repair or a dock, ordered alone, in the selection's order.
    fn mends(
        selection: &[StableId],
        mends: impl Fn(StableId) -> Option<OrdersDirective>,
    ) -> Vec<Order> {
        let mended = selection
            .iter()
            .filter_map(|&unit| Some((unit, mends(unit)?)));
        mended.map(|(unit, mend)| Order::one(unit, mend)).collect()
    }
}

#[cfg(test)]
mod tests {
    use campfire_sim::IdAllocator;

    use super::*;

    #[test]
    fn a_right_click_orders_each_selected_unit_that_may_repair_or_dock_at_the_unit_under_it() {
        // Of a dozer, a whole tank, a hurt tank and a second dozer selected, the dozers may repair
        // the war factory and the hurt tank dock at it: each is ordered alone, in the selection's
        // order, the whole tank not; with the whole tank alone selected, the click orders
        // nothing, and the next module takes it.
        let mut ids = IdAllocator::default();
        let [dozer, whole, hurt, second, factory] = [(); 5].map(|()| ids.allocate());
        let repair = OrdersDirective::Repair { target: factory };
        let dock = OrdersDirective::Dock { target: factory };
        let mends = |unit| match unit {
            unit if unit == dozer || unit == second => Some(repair),
            unit if unit == hurt => Some(dock),
            _ => None,
        };
        assert_eq!(
            RepairClickPlugin::mends(&[dozer, whole, hurt, second], mends),
            vec![
                Order::one(dozer, repair),
                Order::one(hurt, dock),
                Order::one(second, repair)
            ]
        );
        assert_eq!(RepairClickPlugin::mends(&[whole], mends), vec![]);
    }
}
