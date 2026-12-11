use bevy::app::{App, Plugin, Update};
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Res, ResMut};
use campfire_capabilities::Order;
use campfire_net::PendingOrders;
use campfire_orders::OrdersDirective;
use campfire_production::Repairing;
use campfire_sim::{EntityIndex, StableId};

use crate::right_click::{ClickSystems, RightClick};
use crate::selection::Selection;

/// A right click on a unit a selected unit may repair orders each selected unit that may repair
/// it to, and takes the click (repair.md, Repair is a builder's own).
#[derive(Debug)]
pub(crate) struct RepairClickPlugin;

impl Plugin for RepairClickPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, Self::repair.in_set(ClickSystems::Repair));
    }
}

impl RepairClickPlugin {
    fn repair(
        (selection, index, repairing): (
            Res<'_, Selection>,
            Res<'_, EntityIndex>,
            Repairing<'_, '_>,
        ),
        mut click: ResMut<'_, RightClick>,
        mut orders: ResMut<'_, PendingOrders>,
    ) {
        let Some(under) = click.get().and_then(|at| at.under) else {
            return;
        };
        let repairs = |unit| {
            let entity = index.get(unit);
            entity.is_some_and(|entity| repairing.aim(entity, under.id).is_some())
        };
        let repairs = Self::repairs(selection.get(), under.id, repairs);
        if repairs.is_empty() {
            return;
        }
        click.take();
        for repair in repairs {
            orders.push(repair);
        }
    }

    /// The repairs of `target` a right click orders of `selection`: each selected unit that
    /// `repairs` says may repair it, ordered alone, in the selection's order.
    fn repairs(
        selection: &[StableId],
        target: StableId,
        repairs: impl Fn(StableId) -> bool,
    ) -> Vec<Order> {
        let repairing = selection.iter().copied().filter(|&unit| repairs(unit));
        let repair = OrdersDirective::Repair { target };
        repairing.map(|unit| Order::one(unit, repair)).collect()
    }
}

#[cfg(test)]
mod tests {
    use campfire_sim::IdAllocator;

    use super::*;

    #[test]
    fn a_right_click_on_a_hurt_building_orders_each_selected_unit_that_may_repair_it_to() {
        // Of a dozer, a tank and a second dozer selected, the dozers alone may repair the
        // building: each is ordered to repair it alone, in the selection's order; with no dozer
        // selected, the click orders nothing, and the next module takes it.
        let mut ids = IdAllocator::default();
        let [dozer, tank, second, building] = [(); 4].map(|()| ids.allocate());
        let dozers = [dozer, second];
        let may = |unit| dozers.contains(&unit);
        let repair = OrdersDirective::Repair { target: building };
        assert_eq!(
            RepairClickPlugin::repairs(&[dozer, tank, second], building, may),
            vec![Order::one(dozer, repair), Order::one(second, repair)]
        );
        assert_eq!(RepairClickPlugin::repairs(&[tank], building, may), vec![]);
    }
}
