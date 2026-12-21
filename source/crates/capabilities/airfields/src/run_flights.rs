use std::num::NonZeroI64;

use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Has, QueryState, With, Without};
use bevy_ecs::system::Local;
use bevy_ecs::world::World;
use campfire_actions::{ActionBook, ActionTarget, UnslottedCast};
use campfire_declarations::ById;
use campfire_deliveries::Deliveries;
use campfire_math::{Num, Rounding, Vec3};
use campfire_navigation::{FliesOff, FlightData};
use campfire_script::{ActionCast, ScriptsWorld};
use campfire_sim::{MatchRate, Position, SimTick, StableId};
use campfire_units::{
    Dead, Destination, Facing, FlightGoal, MapBook, MoveStep, TurnStep, UnitsWorld, Walk,
};
use campfire_values::{ActionId, Rank, UnitType};

use crate::run::{Run, RunStep};
use crate::run_dive::{DiveStep, DiveTurn};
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

/// An aircraft whose run stepped: its entity and id, its run as it now stands, its delivery's
/// step, and its dive's.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stepped {
    entity: Entity,
    id: StableId,
    run: Run,
    step: RunStep,
    dive: DiveStep,
}

impl RunFlights {
    /// Ends, as the tick ends, the life of each living aircraft of a run that flies off whose
    /// next step along its facing would take it past the bounds, so it leaves with no death, as
    /// Zero Hour's `CleanUpState` removes a transport past `getExtentIncludingBorder`
    /// (04-capabilities/airfields.md, A run flies straight and leaves past the map's bounds).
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
    /// the tick starts, before it moves, as `DeliverPayloadAIUpdate::update` runs its states before
    /// its locomotor, one that flies on along its heading arriving as it passes its aim: one that
    /// comes within reach flies on along its heading; one that turns for a new approach flies to
    /// the point `2.2 ×` its turn radius ahead, its least speed over its turn rate, held to the
    /// bounds, as `ConsiderNewApproachState` does, and one that turns at once to its place; one
    /// that returns flies to its aim; one whose drops end flies off for good or leaves as the tick
    /// ends. Then, in one batch, each drop casts its delivery's action from the aircraft at its
    /// target, for the aircraft's allegiance, none for one of no team; and each drop's delivery, of
    /// an action that has one, sets out from the aircraft at the target, as a slotted cast's sets
    /// out from its caster (04-capabilities/airfields.md, A drop is an action cast at the run's
    /// target; 04-capabilities/airfields.md, A run tries again). Each dive steps alike, whatever
    /// its delivery does: one that starts flies toward the ground, one that ends back to its
    /// height, and each strafe casts its action from the aircraft at its point, held to the bounds,
    /// in the same batch (04-capabilities/airfields.md, A run may dive and strafe).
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
        for ((entity, &id, &held, unit_type), (position, facing, turn, destination), flies_off) in
            aircraft.iter(world)
        {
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
            let mut run = held;
            let step = run.delivery.as_mut().map_or(RunStep::Holds, |delivery| {
                // One that flies off arrives as it passes its aim along its heading, one that
                // walks as its walk ends.
                let arrived = if flies_off {
                    let [x, z] = facing.way();
                    let to_aim = at.ground_offset(delivery.aim);
                    to_aim.x * x + to_aim.z * z <= Num::ZERO
                } else {
                    destination.get().is_none()
                };
                delivery.step(now, at, arrived, ahead)
            });
            let dive = run
                .dive
                .as_mut()
                .map_or(DiveStep::HOLDS, |dive| dive.step(now, at, facing.way()));
            if step != RunStep::Holds || dive != DiveStep::HOLDS || run != held {
                stepped.push(Stepped {
                    entity,
                    id,
                    run,
                    step,
                    dive,
                });
            }
        }
        casts.clear();
        for &Stepped {
            entity,
            id,
            mut run,
            step,
            dive,
        } in &*stepped
        {
            if let RunStep::Ends(_) = step {
                run.delivery = None;
            }
            *world
                .get_mut::<Run>(entity)
                .expect("an aircraft of a run holds its run") = run;
            if let Some(turn) = dive.turn {
                *world
                    .get_mut::<FlightGoal>(entity)
                    .expect("a run's aircraft flies") = match turn {
                    DiveTurn::Starts => FlightGoal::Ground,
                    DiveTurn::Ends => FlightGoal::Height,
                };
            }
            let strafe = run.dive.and_then(|dive| dive.plan.strafe);
            if let Some((at, strafe)) = dive.strafe.zip(strafe)
                && let Some(cast) = Self::cast(world, id, strafe.action, strafe.rank)
            {
                let [x, z] = bounds.clamp_ground([at.x, at.z]);
                let reached = ActionTarget::Point(Vec3::new(x, at.y, z));
                casts.push(UnslottedCast { cast, reached, now });
            }
            match step {
                RunStep::Holds => {}
                RunStep::Delivers | RunStep::Ends(RunEnd::FliesOff) => {
                    world.entity_mut(entity).insert(FliesOff);
                    Walk::go_to(world, entity, None);
                }
                RunStep::Drops => {
                    let delivery = run.delivery.expect("a delivery that drops stays");
                    let drops = delivery.drops;
                    if let Some(cast) = Self::cast(world, id, drops.action, drops.rank) {
                        let reached = ActionTarget::Point(delivery.target);
                        casts.push(UnslottedCast { cast, reached, now });
                    }
                }
                RunStep::Turns { ahead } => {
                    world.entity_mut(entity).remove::<FliesOff>();
                    Walk::go_to(world, entity, Some(ahead));
                }
                RunStep::Returns => {
                    let delivery = run.delivery.expect("a delivery that returns stays");
                    Walk::go_to(world, entity, Some(delivery.aim));
                }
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
        Deliveries::set_out(world, &casts);
    }

    /// The cast of `action` at `rank` from the aircraft `id`, for its allegiance; none for one of
    /// no team.
    pub(crate) fn cast(
        world: &World,
        id: StableId,
        action: ActionId,
        rank: Rank,
    ) -> Option<ActionCast> {
        let allegiance = world.allegiance_of(id)?;
        let package = world
            .resource::<ActionBook>()
            .get(action)
            .expect("a run's action is in the book")
            .package;
        Some(ActionCast {
            action,
            rank,
            caster: id,
            allegiance,
            package,
        })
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
