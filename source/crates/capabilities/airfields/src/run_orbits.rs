use core::ops::ControlFlow;
use std::num::NonZeroUsize;

use bevy_ecs::entity::Entity;
use bevy_ecs::observer::On;
use bevy_ecs::query::{QueryState, Without};
use bevy_ecs::system::{Local, Query, Res, SystemParam, SystemState};
use bevy_ecs::world::World;
use campfire_actions::{
    ActionBook, ActionSlots, ActionTarget, AttackAim, AttackTarget, ProgressDues, TargetTest,
    Targets, UnslottedCast,
};
use campfire_declarations::ServerForm;
use campfire_deliveries::Deliveries;
use campfire_geometry::Placed;
use campfire_math::{Distance, Num, RngStream, Vec3};
use campfire_navigation::FliesOff;
use campfire_script::ScriptsWorld;
use campfire_sim::{Position, SimRng, SimTick, StableId};
use campfire_units::{Dead, GridBuild, MapBook, OrderKind, UnitOrdered, UnitsNear, Walk};
use campfire_values::{TagSet, Team, UnitTags};
use campfire_vision::SeenTargets;

use crate::run::Run;
use crate::run_flights::RunFlights;
use crate::run_orbit::{FirePlan, OrbitFire, OrbitStep, RunOrbit};

/// The draws of each orbit's second, by its aircraft.
const SECOND_STREAM: RngStream = RngStream::new("airfields.orbit_second");

/// The orbits of runs' aircraft (04-capabilities/airfields.md, A run may orbit;
/// 04-capabilities/airfields.md, An orbit fires at its mark).
#[derive(Debug)]
pub(crate) struct RunOrbits;

/// The living aircraft of runs, where they stand.
type OrbitAircraft<'w> = QueryState<(Entity, &'w StableId, &'w Run, &'w Position), Without<Dead>>;

/// The orbits' scratch: the aircraft that stepped, the aims of their attacks, and their seconds'
/// casts.
type OrbitScratch<'s> = (
    Local<'s, Vec<Orbited>>,
    Local<'s, Vec<OrbitAim>>,
    Local<'s, Vec<UnslottedCast>>,
);

/// What an orbit's look reads: the targets an attack may take, what each team sees, the grid of
/// the units, the actions' book, and each aircraft's team, slots and tags.
#[derive(SystemParam, Debug)]
pub(crate) struct OrbitView<'w, 's> {
    targets: Targets<'w, 's>,
    seen: SeenTargets<'w, 's, ServerForm>,
    near: UnitsNear<'w>,
    book: Res<'w, ActionBook>,
    gunners: Query<
        'w,
        's,
        (
            &'static Team,
            &'static ActionSlots,
            Option<&'static UnitTags>,
        ),
    >,
}

/// An aircraft whose orbit stepped: its entity and id, its orbit as it now stands, and its step.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Orbited {
    entity: Entity,
    id: StableId,
    orbit: RunOrbit,
    step: OrbitStep,
}

/// What an aircraft's attacks aim at from now on, none once it ceases fire.
#[derive(Debug, Clone, Copy)]
pub(crate) struct OrbitAim {
    entity: Entity,
    id: StableId,
    aim: Option<AttackAim>,
}

/// A unit a look may take: how far its center lies from the mark, squared, in bits, and its
/// stable id, so the least is the nearest, the lower id at one distance.
type Candidate = (u128, StableId);

impl RunOrbits {
    /// The observer that aims the orbit of an aircraft its player aims, as
    /// `setSpecialPowerOverridableDestination` sets the gunship's override destination.
    pub(crate) fn aimed(ordered: On<'_, '_, UnitOrdered>, mut runs: Query<'_, '_, &mut Run>) {
        let OrderKind::Aim { to } = ordered.order else {
            return;
        };
        let Ok(mut run) = runs.get_mut(ordered.entity) else {
            return;
        };
        if let Some(orbit) = &mut run.orbit {
            orbit.aim([to.x, to.z]);
        }
    }

    /// Steps the orbit of each living aircraft of one, in the query's order, at its place as the
    /// tick starts: each flies toward its orbit's point, and each that departs flies off for good
    /// along its heading and ceases fire. Each look aims the aircraft's attacks at the unit it
    /// finds, else at its shot's point when a weapon of it selects the ground, else at nothing;
    /// and each second casts its action from the aircraft at its shot's point, off by its draws,
    /// held to the bounds, in one batch, its delivery setting out from the aircraft, as a strafe's
    /// does. The unit grid is built again before the looks.
    pub(crate) fn orbit(
        world: &mut World,
        aircraft: &mut OrbitAircraft<'_>,
        (grid, view): (
            &mut SystemState<GridBuild<'_, '_>>,
            &mut SystemState<OrbitView<'_, '_>>,
        ),
        (mut stepped, mut aims, mut casts): OrbitScratch<'_>,
    ) {
        let now = world.resource::<SimTick>().start();
        stepped.clear();
        for (entity, &id, run, position) in aircraft.iter(world) {
            let Some(mut orbit) = run.orbit else {
                continue;
            };
            let step = orbit.step(now, position.get());
            stepped.push(Orbited {
                entity,
                id,
                orbit,
                step,
            });
        }
        if stepped.is_empty() {
            return;
        }
        aims.clear();
        let looks = stepped
            .iter()
            .any(|orbited| matches!(orbited.step, OrbitStep::Flies { fire: Some(_), .. }));
        if looks {
            grid.get_mut(world)
                .expect("a grid build is always valid")
                .refresh();
            let view = view.get(world).expect("an orbit's view is always valid");
            for orbited in &*stepped {
                let OrbitStep::Flies {
                    fire: Some(fire), ..
                } = orbited.step
                else {
                    continue;
                };
                let from = world
                    .get::<Position>(orbited.entity)
                    .expect("an aircraft stands at a place")
                    .get();
                let fired = &orbited.orbit.plan.fire;
                aims.push(OrbitAim {
                    entity: orbited.entity,
                    id: orbited.id,
                    aim: view.aim(orbited, from, fired, fire),
                });
            }
        }
        let bounds = world.resource::<MapBook>().bounds;
        casts.clear();
        for &Orbited {
            entity,
            id,
            orbit,
            step,
        } in &*stepped
        {
            let held = match step {
                OrbitStep::Flies { .. } => Some(orbit),
                OrbitStep::Departs => None,
            };
            world
                .get_mut::<Run>(entity)
                .expect("an aircraft of an orbit holds its run")
                .orbit = held;
            match step {
                OrbitStep::Flies { to, fire } => {
                    Walk::go_to(world, entity, Some(to));
                    let second = orbit.plan.fire.second;
                    let Some((fire, second)) = fire.filter(|fire| fire.second).zip(second) else {
                        continue;
                    };
                    let Some(cast) = RunFlights::cast(world, id, second.action, second.rank) else {
                        continue;
                    };
                    let mut draws = world.resource::<SimRng>().open(SECOND_STREAM, id);
                    let whole = second.spread.floor();
                    let choices = u64::try_from(2 * whole + 1)
                        .ok()
                        .and_then(|choices| usize::try_from(choices).ok())
                        .and_then(NonZeroUsize::new)
                        .expect("a spread within the world's bound counts its choices");
                    let mut off = || {
                        let pick = i64::try_from(draws.pick(choices));
                        Num::int(pick.expect("a pick below a spread's choices fits") - whole)
                    };
                    let [x, z] = [off(), off()];
                    let [x, z] = bounds.clamp_ground([fire.shot.x + x, fire.shot.z + z]);
                    let reached = ActionTarget::Point(Vec3::new(x, fire.shot.y, z));
                    casts.push(UnslottedCast { cast, reached, now });
                }
                OrbitStep::Departs => {
                    world.entity_mut(entity).insert(FliesOff);
                    Walk::go_to(world, entity, None);
                    aims.push(OrbitAim {
                        entity,
                        id,
                        aim: None,
                    });
                }
            }
        }
        for &OrbitAim { entity, id, aim } in &*aims {
            let target = aim.map(AttackTarget::ordered);
            ProgressDues::change(world, id, entity, |progress, dues| {
                progress.set_attack_target(target, dues);
            });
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
}

impl OrbitView<'_, '_> {
    /// What the look `fire` of `orbited`, of the fire `plan`, from its aircraft at `from`, aims
    /// its attacks at: of the units its team sees that a weapon of it may attack, whose bodies
    /// come within the plan's sight of its mark and whose centers stand strictly past its
    /// clearance from the aircraft on the ground plane, the one whose center lies nearest the
    /// mark, the lower stable id at one distance, as `SpectreGunshipUpdate` takes the first fair
    /// one sorted near to far within its reticle; else its shot's point, when a weapon of it
    /// selects the ground; else none, as for an aircraft of no team or no slots.
    fn aim(
        &self,
        orbited: &Orbited,
        from: Vec3,
        plan: &FirePlan,
        fire: OrbitFire,
    ) -> Option<AttackAim> {
        let (&team, slots, tags) = self.gunners.get(orbited.entity).ok()?;
        let test = TargetTest {
            book: &self.book,
            targets: &self.targets,
            team,
            tags: tags.map_or(TagSet::NONE, |tags| tags.tags),
        };
        let sight = Distance::new(plan.sight).expect("a sight's rule holds it not below 0");
        let look = Placed::point(fire.look);
        let metric = self.targets.metric();
        let mut best: Option<Candidate> = None;
        self.near
            .current()
            .visit_near(fire.look, plan.sight, |entry| {
                let other = entry.id;
                if other == orbited.id {
                    return ControlFlow::Continue(());
                }
                let Some(unit) = self.targets.enemy(team, other) else {
                    return ControlFlow::Continue(());
                };
                let near = metric
                    .offset(fire.look, unit.position)
                    .length_squared_bits();
                let fair = !from.within_ground(unit.position, plan.clear);
                let candidate = (near, other);
                if best.is_some_and(|best| candidate >= best)
                    || !fair
                    || !self.targets.reaches(look, sight, &unit)
                    || !self.seen.sees(team, other)
                    || !slots.may_attack(&test, AttackAim::Enemy(other))
                {
                    return ControlFlow::Continue(());
                }
                best = Some(candidate);
                ControlFlow::Continue(())
            });
        if let Some((_, unit)) = best {
            return Some(AttackAim::Enemy(unit));
        }
        let ground = AttackAim::Ground(fire.shot);
        slots.may_attack(&test, ground).then_some(ground)
    }
}
