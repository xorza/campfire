use std::num::NonZeroI64;

use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Has, QueryState, With, Without};
use bevy_ecs::system::Local;
use bevy_ecs::world::World;
use campfire_actions::{ActionBook, ActionTarget, UnslottedCast};
use campfire_declarations::ById;
use campfire_deliveries::{Deliverers, Delivering, Launcher};
use campfire_math::{Num, Rounding, Vec3};
use campfire_navigation::FlightData;
use campfire_script::{ActionCast, ScriptsWorld};
use campfire_sim::{MatchRate, Position, SimTick, SimWorld, StableId};
use campfire_units::{
    Dead, Destination, Facing, FliesOff, MapBook, MoveStep, TurnStep, UnitsWorld, Walk,
};
use campfire_values::UnitType;

use crate::run::{Run, RunDelivery, RunStep};
use crate::run_end::RunEnd;
use crate::run_entries::{RunEntries, RunEntry};

/// The runs' aircraft, which enter the map as their entries come due and leave it past its bounds.
#[derive(Debug)]
pub(crate) struct RunFlights;

/// The living aircraft of runs that fly off, and how far each steps.
type FlyingOff<'w> = QueryState<
    (Entity, &'w Position, &'w Facing, &'w MoveStep),
    (With<Run>, With<FliesOff>, Without<Dead>),
>;

/// The living aircraft of runs, with what their deliveries read.
type RunAircraft<'w> = QueryState<
    (
        (Entity, &'w StableId, &'w Run, &'w UnitType),
        (
            &'w Position,
            &'w Facing,
            Option<&'w TurnStep>,
            &'w Destination,
        ),
        Has<FliesOff>,
    ),
    Without<Dead>,
>;

/// An aircraft whose delivery stepped: its entity and id, its delivery as it now stands, and its
/// step.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stepped {
    entity: Entity,
    id: StableId,
    delivery: RunDelivery,
    step: RunStep,
}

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

    /// Steps the delivery of each living aircraft of a run in the query's order, at its place as
    /// the tick starts, before it moves, as `DeliverPayloadAIUpdate::update` runs its states
    /// before its locomotor, one that flies on along its heading arriving as it passes its aim:
    /// one that comes within reach flies on along its heading; one that
    /// turns for a new approach flies to the point `2.2 ×` its turn radius ahead, its least speed
    /// over its turn rate, held to the bounds, as `ConsiderNewApproachState` does, and one that
    /// turns at once to its place; one that returns flies to its aim; one whose drops end flies
    /// off for good or leaves as the tick ends. Then, in one batch, each drop casts its delivery's
    /// action from the aircraft at its target, for the aircraft's allegiance, none for one of no
    /// team; and each drop's delivery, of an action that has one, sets out from the aircraft at
    /// the target, as a slotted cast's sets out from its caster (strikes-from-the-air.md, A drop is
    /// an action cast at the run's target; strikes-from-the-air.md, A run tries again).
    pub(crate) fn deliver(
        world: &mut World,
        aircraft: &mut RunAircraft<'_>,
        (mut stepped, mut casts): (Local<'_, Vec<Stepped>>, Local<'_, Vec<UnslottedCast>>),
    ) {
        let now = world.resource::<SimTick>().start();
        let bounds = world.resource::<MapBook>().bounds;
        let flights = world.resource::<ById<UnitType, FlightData>>();
        let hz = NonZeroI64::from(world.resource::<MatchRate>().hz()).get();
        stepped.clear();
        for ((entity, &id, run, unit_type), (position, facing, turn, destination), flies_off) in
            aircraft.iter(world)
        {
            let Some(held) = run.0 else {
                continue;
            };
            let at = position.get();
            let ahead = || {
                let Some(turn) = turn else {
                    return Some(at);
                };
                if turn.get() == Num::ZERO {
                    return None;
                }
                let wings = flights.get(*unit_type).and_then(FlightData::wings);
                let least = wings.expect("a run's type flies on wings").least_speed();
                let far = Vec3::BOUND * Num::int(2);
                let rate = Num::PI.checked_mul(turn.get(), Rounding::NearestEven);
                let rate = rate.and_then(|rate| rate.checked_mul_int(hz));
                let distance = rate.and_then(|rate| {
                    least.checked_mul_div(
                        Num::int(396) / Num::int(180),
                        rate,
                        Rounding::NearestEven,
                    )
                });
                let distance = distance.map_or(far, |distance| distance.min(far));
                let [x, z] = facing.way();
                let [x, z] = bounds.clamp_ground([at.x + x * distance, at.z + z * distance]);
                Some(Vec3::new(x, at.y, z))
            };
            // One that flies off arrives as it passes its aim along its heading, one that walks
            // as its walk ends.
            let arrived = if flies_off {
                let [x, z] = facing.way();
                let to_aim = at.ground_offset(held.aim);
                to_aim.x * x + to_aim.z * z <= Num::ZERO
            } else {
                destination.get().is_none()
            };
            let mut delivery = held;
            let step = delivery.step(now, at, arrived, ahead);
            if step != RunStep::Holds || delivery != held {
                stepped.push(Stepped {
                    entity,
                    id,
                    delivery,
                    step,
                });
            }
        }
        casts.clear();
        for &Stepped {
            entity,
            id,
            delivery,
            step,
        } in &*stepped
        {
            let left = match step {
                RunStep::Ends(_) => None,
                _ => Some(delivery),
            };
            world
                .get_mut::<Run>(entity)
                .expect("an aircraft of a run holds its run")
                .0 = left;
            match step {
                RunStep::Holds => {}
                RunStep::Delivers | RunStep::Ends(RunEnd::FliesOff) => {
                    world.entity_mut(entity).insert(FliesOff);
                    Walk::go_to(world, entity, None);
                }
                RunStep::Drops => {
                    let drops = delivery.drops;
                    let Some(allegiance) = world.allegiance_of(id) else {
                        continue;
                    };
                    let package = world
                        .resource::<ActionBook>()
                        .get(drops.action)
                        .expect("a run's drop is in the book")
                        .package;
                    let cast = ActionCast {
                        action: drops.action,
                        rank: drops.rank,
                        caster: id,
                        allegiance,
                        package,
                    };
                    let reached = ActionTarget::Point(delivery.target);
                    casts.push(UnslottedCast { cast, reached, now });
                }
                RunStep::Turns { ahead } => {
                    world.entity_mut(entity).remove::<FliesOff>();
                    Walk::go_to(world, entity, Some(ahead));
                }
                RunStep::Returns => Walk::go_to(world, entity, Some(delivery.aim)),
                RunStep::Ends(RunEnd::Vanishes) => world.end_life(entity, now),
            }
        }
        if casts.is_empty() {
            return;
        }
        world.script_batch(|batch| {
            let ctx = &batch.ctx().clone();
            for &cast in &*casts {
                cast.run(batch, ctx);
            }
        });
        for &UnslottedCast { cast, reached, .. } in &*casts {
            let book = world.resource::<ActionBook>();
            let Some(delivery) = book.get(cast.action).and_then(|action| action.delivery) else {
                continue;
            };
            let from = world.entity_of(cast.caster).map(|entity| {
                world
                    .get::<Position>(entity)
                    .expect("an aircraft stands")
                    .get()
            });
            let Some(from) = from else {
                continue;
            };
            let by = Delivering {
                source: cast.caster,
                action: cast.action,
                rank: cast.rank,
                start: None,
                launch: None,
            };
            let deliver = world.resource::<Deliverers>().of(delivery.capability);
            deliver(world, Launcher { by, delivery }, from, reached);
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
