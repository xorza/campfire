use bevy_ecs::entity::Entity;
use bevy_ecs::query::{QueryState, With, Without};
use bevy_ecs::system::Local;
use bevy_ecs::world::World;
use campfire_math::Vec3;
use campfire_sim::{Position, SimTick};
use campfire_units::{Dead, Facing, FliesOff, MapBook, MoveStep, UnitsWorld};

use crate::run::Run;
use crate::run_entries::{RunEntries, RunEntry};

/// The runs' aircraft, which enter the map as their entries come due and leave it past its bounds.
#[derive(Debug)]
pub(crate) struct RunFlights;

/// The living aircraft of runs that fly off, and how far each steps.
type FlyingOff<'w> = QueryState<
    (Entity, &'w Position, &'w Facing, &'w MoveStep),
    (With<Run>, With<FliesOff>, Without<Dead>),
>;

impl RunFlights {
    /// Ends, as the tick ends, the life of each living aircraft of a run that flies off whose
    /// next step along its facing would take it past the bounds, so it leaves with no death, as
    /// Zero Hour's `CleanUpState` removes a transport past `getExtentIncludingBorder`
    /// (strikes-from-the-air.md, A run flies straight and leaves past the map's bounds).
    pub(crate) fn leave(
        world: &mut World,
        aircraft: &mut FlyingOff<'_>,
        mut leaving: Local<'_, Vec<Entity>>,
    ) {
        let bounds = world.resource::<MapBook>().bounds;
        let now = world.resource::<SimTick>().start();
        leaving.clear();
        leaving.extend(
            aircraft
                .iter(world)
                .filter(|&(_, position, facing, step)| {
                    let at = position.get();
                    let [x, z] = facing.way();
                    let next = Vec3::new(at.x + x * step.get(), at.y, at.z + z * step.get());
                    !bounds.contains(next)
                })
                .map(|(entity, ..)| entity),
        );
        for &entity in &*leaving {
            world.end_life(entity, now);
        }
    }

    /// Spawns each aircraft of a run whose entry is due, in the entries' order.
    pub(crate) fn enter(world: &mut World, mut due: Local<'_, Vec<RunEntry>>) {
        let now = world.resource::<SimTick>().start();
        due.clear();
        world.resource_mut::<RunEntries>().take_due(now, &mut due);
        for entry in due.drain(..) {
            entry.enter(world);
        }
    }
}
