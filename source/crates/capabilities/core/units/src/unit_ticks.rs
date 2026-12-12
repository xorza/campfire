use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Or, QueryState, With, Without};
use bevy_ecs::system::{Local, Query, Res, ResMut};
use bevy_ecs::world::World;
use campfire_sim::{DueIndex, DueUnit, EntityIndex, Keyed, Ordered, Position, SimTick, StableId};

use crate::contracts::lifespan::Lifespan;
use crate::contracts::stuck::Stuck;
use crate::contracts::tethered::Tethered;
use crate::contracts::timed_death::TimedDeath;
use crate::kind::dead::Dead;
use crate::spawning::new_unit_states::NewUnitStates;
use crate::units_world::UnitsWorld;

/// The core's systems of each tick: the stuck units that follow their hosts, the timed deaths
/// and lives that end with it, the ties that break, and the writes it left to units that never
/// spawned.
#[derive(Debug)]
pub(crate) struct UnitTicks;

impl UnitTicks {
    /// Drops, as each tick ends, the writes of its calls to units they made that never spawned:
    /// a unit takes its writes as it spawns within the tick.
    pub(super) fn drop_unspawned_states(mut new_states: ResMut<'_, NewUnitStates>) {
        new_states.clear();
    }

    /// Puts each stuck unit at its host's place, written in place, as Zero Hour's
    /// `StickyBombUpdate` moves its bomb to its target each frame; one whose host is gone stays
    /// where it stood, and leaves as the tick ends. A host is no stuck unit, as no stuck unit is
    /// a target its spawn's list may reach.
    pub(super) fn follow_hosts(
        mut stuck: Query<'_, '_, (&Stuck, &mut Position)>,
        hosts: Query<'_, '_, &Position, Without<Stuck>>,
        index: Res<'_, EntityIndex>,
    ) {
        for (stuck, mut place) in &mut stuck {
            let host = index
                .get(stuck.host())
                .and_then(|host| hosts.get(host).ok());
            if let Some(&host) = host
                && *place != host
            {
                *place = host;
            }
        }
    }

    /// Takes whole the life of each unit whose timed death comes due this tick, after the tick's
    /// damage, so the tick's deaths find it and its death actions run; a unit of no life, which
    /// no death ends, keeps living, as a script's kill leaves it. It visits only the units the
    /// index of the deaths due holds, in a buffer it keeps, in their due order; a dead unit's
    /// death waits until it lives again.
    pub(super) fn expire(
        world: &mut World,
        units: &mut QueryState<(&StableId, &TimedDeath), Without<Dead>>,
        (mut due, mut dying): (Local<'_, Vec<DueUnit>>, Local<'_, Vec<StableId>>),
    ) {
        let now = world.resource::<SimTick>().start();
        due.clear();
        world
            .resource_mut::<DueIndex<TimedDeath>>()
            .take_due(now, &mut due);
        dying.clear();
        dying.extend(due.iter().filter_map(|due| {
            let (&id, death) = units.get(world, due.entity).ok()?;
            (death.tick() <= now).then_some(id)
        }));
        for &id in &*dying {
            world.drain_life(id);
        }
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

    /// Removes, as the tick ends, each living unit stuck to a host or tethered to a maker that died
    /// or left, with no death, as Zero Hour destroys a sticky bomb whose target is gone and the
    /// special objects of an owner that dies (demolitions-and-mines.md, A charge is a unit stuck
    /// to its target; demolitions-and-mines.md, A remote charge waits for its maker). It visits
    /// the tied units alone, as few as their makers' casts left, in buffers it keeps, and hands
    /// the batch to the removal in stable-id order.
    pub(super) fn leave_ties(
        world: &mut World,
        units: &mut QueryState<
            (Entity, &StableId, Option<&Stuck>, Option<&Tethered>),
            (Or<(With<Stuck>, With<Tethered>)>, Without<Dead>),
        >,
        (mut order, mut gone): (Local<'_, Ordered>, Local<'_, Vec<Entity>>),
    ) {
        let index = world.resource::<EntityIndex>();
        let lost = |id: StableId| {
            index
                .get(id)
                .is_none_or(|entity| world.entity(entity).contains::<Dead>())
        };
        let tied = units
            .iter(world)
            .filter_map(|(entity, &id, stuck, tethered)| {
                let host = stuck.is_some_and(|stuck| lost(stuck.host()));
                let maker = tethered.is_some_and(|tethered| lost(tethered.maker()));
                (host || maker).then_some(Keyed { id, entity })
            });
        gone.clear();
        gone.extend(order.sort(tied).iter().map(|keyed| keyed.entity));
        world.remove_units(&gone);
    }
}
