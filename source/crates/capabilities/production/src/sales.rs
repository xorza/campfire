use bevy_ecs::entity::Entity;
use bevy_ecs::query::Without;
use bevy_ecs::system::{Commands, Local, Query, Res};
use bevy_ecs::world::World;
use campfire_declarations::ById;
use campfire_players::{PlayerResources, PlayerRowsMut};
use campfire_sim::{SimTick, StableId};
use campfire_units::{Dead, Owner, RiderFate, RidersCalledOut, UnitsWorld};
use campfire_values::UnitType;

use crate::sell_data::SellSpec;
use crate::sold::Sold;

/// The sales of buildings (04-capabilities/production.md, A building may be sold).
#[derive(Debug)]
pub(crate) struct Sales;

impl Sales {
    /// Ends each sale whose time passed, by stable id: its player gets its type's refund, and it
    /// goes with no death, as `BuildAssistant::update` destroys a sold object, the riders still
    /// in it with it; a refund that would
    /// carry an amount past an `i64` is not paid. A sold unit that died first refunds nothing.
    pub(super) fn end_sales(
        tick: Res<'_, SimTick>,
        sales: Res<'_, ById<UnitType, SellSpec>>,
        sold: Query<'_, '_, (Entity, &StableId, &Sold, &UnitType, &Owner), Without<Dead>>,
        mut resources: PlayerRowsMut<'_, '_, PlayerResources>,
        mut commands: Commands<'_, '_>,
        mut ended: Local<'_, Vec<(StableId, Entity)>>,
    ) {
        let now = tick.start();
        ended.clear();
        ended.extend(
            (sold.iter())
                .filter(|(_, _, sold, _, _)| sold.until() <= now)
                .map(|(entity, &id, ..)| (id, entity)),
        );
        ended.sort_unstable();
        for &(_, entity) in &*ended {
            let (_, _, _, &unit_type, &owner) = sold.get(entity).expect("an ended sale's unit");
            let spec = sales
                .get(unit_type)
                .expect("a sold unit's type has its sale");
            if let Some(mut player) = resources.of_player_slot_mut(owner.player_slot()) {
                player.refund(&spec.refund);
            }
            commands.trigger(RidersCalledOut {
                entity,
                fate: RiderFate::Go,
            });
            commands.queue(move |world: &mut World| world.remove_units(&[entity]));
        }
    }
}
