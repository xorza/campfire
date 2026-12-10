use bevy_ecs::entity::Entity;
use bevy_ecs::query::{QueryState, Without};
use bevy_ecs::system::{Local, ResMut};
use bevy_ecs::world::World;
use campfire_sim::{DueIndex, DueUnit, SimTick};

use crate::contracts::lifespan::Lifespan;
use crate::kind::dead::Dead;
use crate::spawning::new_unit_states::NewUnitStates;
use crate::units_world::UnitsWorld;

/// The core's systems that bound each tick: the timed lives that end with it, and the writes it
/// left to units that never spawned.
#[derive(Debug)]
pub(crate) struct UnitTicks;

impl UnitTicks {
    /// Drops, as each tick ends, the writes of its calls to units they made that never spawned:
    /// a unit takes its writes as it spawns within the tick.
    pub(super) fn drop_unspawned_states(mut new_states: ResMut<'_, NewUnitStates>) {
        new_states.clear();
    }

    /// Removes each unit whose timed life ends with this tick, at its end, as the dead go: it is
    /// seen and sees in this tick's Vision stage for the last time. It visits only the units
    /// the index of the lives that end holds due, in a buffer it keeps, and hands the tick's
    /// batch to the removal in their due order. A dead unit is its death's to remove, which may
    /// keep it for a later stage, so its life waits until it lives again.
    pub(super) fn end_lifespans(
        world: &mut World,
        units: &mut QueryState<&Lifespan, Without<Dead>>,
        (mut due, mut ended): (Local<'_, Vec<DueUnit>>, Local<'_, Vec<Entity>>),
    ) {
        let now = world.resource::<SimTick>().start();
        due.clear();
        world
            .resource_mut::<DueIndex<Lifespan>>()
            .take_due(now, &mut due);
        ended.clear();
        ended.extend(due.iter().map(|due| due.entity).filter(|&entity| {
            (units.get(world, entity)).is_ok_and(|lifespan| lifespan.ends_after(now))
        }));
        world.remove_units(&ended);
    }
}
