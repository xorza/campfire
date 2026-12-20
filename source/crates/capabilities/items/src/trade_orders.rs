use bevy_ecs::system::{Local, Res};
use campfire_actions::{ProgressIndexes, SlotsMut, UseGroup};
use campfire_declarations::ServerForm;
use campfire_players::{
    GainKind, OrderedUnits, PlayerResources, PlayerRowsMut, ResourceAmount, TickCommands,
};
use campfire_values::ItemId;
use campfire_values::Team;
use campfire_vision::SeenTargets;

use crate::inventory::{CarrierSlots, Inventory};
use crate::item_book::ItemBook;
use crate::items_directive::ItemsDirective;
use crate::shopping::Shopping;

/// The tick's orders that buy, sell or swap items.
#[derive(Debug)]
pub struct TradeOrders;

/// What a trade does at its shop: buys an item type, or sells the stack of a slot.
#[derive(Debug, Clone, Copy)]
enum Deal {
    Buy(ItemId),
    Sell(u8),
}

/// A carrier, as a trade changes it: its team, which sees the shop, its inventory, its use group
/// and its slots.
type Carrier = (
    Option<&'static Team>,
    &'static mut Inventory,
    &'static UseGroup,
    Option<SlotsMut>,
);

impl TradeOrders {
    /// Applies each buy, sale and swap of the tick, in input order, to each of its units by stable
    /// id, so a later one in the tick sees what an earlier one changed: to a unit its player
    /// controls that carries an inventory, dead or not. A buy and a sale name a living shop unit,
    /// which the unit's vision group sees and which must serve the unit; see `Shopping::serving`.
    /// A buy of an item the shop sells pays its price, which the player affords, and needs room
    /// for the item once the components it gives up left; a sale gives back what
    /// `Shopping::sale` says, which the player's amount holds. A swap swaps two of the unit's
    /// slots anywhere. Each slot whose item type
    /// changes holds its new item's action, or none, afresh; a swapped slot keeps its action's
    /// cooldown. An order that fails a check is dropped: a client can send anything. A client
    /// predicts no trade, as its resources and slots come from the server.
    pub(super) fn trade_items(
        (mut orders, book): (TickCommands<'_, '_, ItemsDirective>, Res<'_, ItemBook>),
        (shopping, visible): (Shopping<'_, '_>, SeenTargets<'_, '_, ServerForm>),
        mut resources: PlayerRowsMut<'_, '_, PlayerResources>,
        mut units: OrderedUnits<'_, '_, Carrier>,
        mut indexes: ProgressIndexes<'_>,
        (mut given_up, mut before): (Local<'_, Vec<u32>>, Local<'_, Vec<Option<ItemId>>>),
    ) {
        orders.for_each(|order| {
            let directive = order.directive;
            units.for_each_mut(
                &order,
                |unit, entity, (team, mut inventory, &group, slots)| {
                    let (shop, deal) = match directive {
                        ItemsDirective::Swap { from, to } => {
                            // A swap of a slot with itself, or past the slots, changes nothing.
                            let held_slots = inventory.slots().len();
                            if from == to || usize::from(from.max(to)) >= held_slots {
                                return;
                            }
                            let carrier = slots.map(|held| CarrierSlots {
                                unit: held,
                                dues: indexes.of(unit, entity),
                                group,
                            });
                            inventory.swap_with(from, to, carrier);
                            return;
                        }
                        ItemsDirective::Buy { item, shop } => (shop, Deal::Buy(item)),
                        ItemsDirective::Sell { stack, shop } => (shop, Deal::Sell(stack)),
                    };
                    let sees = team.is_some_and(|&team| visible.sees(team, shop));
                    let Some(shop) = shopping.serving(shop, unit).filter(|_| sees) else {
                        return;
                    };
                    let Some(mut held) = resources.of_player_slot_mut(order.player_slot) else {
                        return;
                    };
                    let resource = shop.resource();
                    inventory.note(&mut before);
                    match deal {
                        Deal::Buy(item) => {
                            let Some(purchase) =
                                shopping.purchase(shop, &inventory, item, &mut given_up)
                            else {
                                return;
                            };
                            if !purchase.room || held.amount(resource) < purchase.price {
                                return;
                            }
                            held.pay(&[ResourceAmount {
                                resource,
                                amount: purchase.price,
                            }]);
                            inventory.complete(&book, item, &given_up);
                        }
                        Deal::Sell(slot) => {
                            let Some(&Some(carried)) = inventory.slots().get(usize::from(slot))
                            else {
                                return;
                            };
                            let Some(refund) = shopping.sale(shop, carried) else {
                                return;
                            };
                            if held.try_gain(resource, refund, GainKind::Refund).is_none() {
                                return;
                            }
                            inventory.take(slot);
                        }
                    }
                    if let Some(held) = slots {
                        let carrier = CarrierSlots {
                            unit: held,
                            dues: indexes.of(unit, entity),
                            group,
                        };
                        inventory.follow(&book, carrier, &before);
                    }
                },
            );
        });
    }
}
