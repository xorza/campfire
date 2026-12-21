use bevy::app::{App, Plugin, Update};
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Res, ResMut};
use campfire_capabilities::Order;
use campfire_interaction::Using;
use campfire_orders::OrdersDirective;
use campfire_session::PendingOrders;
use campfire_sim::{EntityIndex, StableId};

use crate::right_click::{ClickSystems, RightClick};
use crate::selection::Selection;

/// A right click on a unit that selected units may use orders each of them to use it; else a right
/// click on a container orders each selected unit that may enter it in (02-engine-core.md, The
/// client orders entries by the right click); either takes the click.
#[derive(Debug)]
pub(crate) struct UseClickPlugin;

impl Plugin for UseClickPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, Self::use_unit.in_set(ClickSystems::Use));
    }
}

impl UseClickPlugin {
    fn use_unit(
        (selection, index, using): (Res<'_, Selection>, Res<'_, EntityIndex>, Using<'_, '_>),
        mut click: ResMut<'_, RightClick>,
        mut orders: ResMut<'_, PendingOrders>,
    ) {
        let Some(under) = click.get().and_then(|at| at.under) else {
            return;
        };
        let target = under.id;
        let uses = |unit| {
            index
                .get(unit)
                .is_some_and(|unit| using.of(unit, target).is_some())
        };
        let enters = |unit| {
            let entity = index.get(unit);
            entity.is_some_and(|entity| using.entry(entity, target).is_some())
        };
        let mut ordered = Self::each(selection.get(), OrdersDirective::Use { target }, uses);
        if ordered.is_empty() {
            ordered = Self::each(selection.get(), OrdersDirective::Enter { target }, enters);
        }
        if ordered.is_empty() {
            return;
        }
        click.take();
        for order in ordered {
            orders.push(order);
        }
    }

    /// The orders of `directive` a right click gives `selection`: each selected unit that `takes`
    /// says may carry it out, ordered alone, in the selection's order.
    fn each(
        selection: &[StableId],
        directive: OrdersDirective,
        takes: impl Fn(StableId) -> bool,
    ) -> Vec<Order> {
        let taking = selection.iter().copied().filter(|&unit| takes(unit));
        taking.map(|unit| Order::one(unit, directive)).collect()
    }
}

#[cfg(test)]
mod tests {
    use campfire_sim::IdAllocator;

    use super::*;

    #[test]
    fn a_right_click_on_a_container_orders_each_selected_unit_that_may_enter_it_in() {
        // Of a Ranger, a tank and a second Ranger selected, the Rangers alone may enter the
        // Humvee: each is ordered in alone, in the selection's order; of none that may, none.
        let mut ids = IdAllocator::default();
        let [ranger, tank, second, humvee] = [(); 4].map(|()| ids.allocate());
        let selection = [ranger, tank, second];
        let enter = OrdersDirective::Enter { target: humvee };
        assert_eq!(
            UseClickPlugin::each(&selection, enter, |unit| unit != tank),
            [Order::one(ranger, enter), Order::one(second, enter)]
        );
        assert_eq!(UseClickPlugin::each(&selection, enter, |_| false), []);
    }
}
