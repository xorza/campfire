use std::ops::ControlFlow;

use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Has, With, Without};
use bevy_ecs::system::{Local, Query, Res, SystemState};
use bevy_ecs::world::World;
use campfire_actions::{ActionBook, ActionTarget, Targets, UnslottedCast};
use campfire_declarations::ById;
use campfire_geometry::Placed;
use campfire_math::{Num, Vec3};
use campfire_script::{ActionCast, ScriptsWorld};
use campfire_sim::{Position, SimTick, StableId};
use campfire_units::{Body, BodyForm, Dead, Facing, MoveStep, Owner, UnitsNear, UnitsWorld};
use campfire_values::{Allegiance, Rank, TagSet, Team, UnitTags, UnitType};

use crate::gait::Gait;
use crate::pathing_grid::PathingGrid;
use crate::rail::offstage::Offstage;
use crate::rail::on_rail::OnRail;
use crate::rail::rail_book::RailBook;
use crate::rail::rail_run::{RailDrive, RailRun};
use crate::rail::railcar_spec::RailcarSpec;
use crate::rail::rolling::Rolling;
use crate::unit_navigation_data::UnitNavigationData;

/// The railcars' passes: their run along their rails, and what they strike and push as they roll.
#[derive(Debug)]
pub(crate) struct Railcars;

/// The living railcars.
type RailUnits = Query<
    'static,
    'static,
    (
        (Entity, &'static OnRail, &'static RailRun),
        &'static UnitType,
        Option<&'static UnitTags>,
    ),
    Without<Dead>,
>;

/// What the run of the railcars reads: them, and the books of their rails and their types.
type Runs = (
    RailUnits,
    Res<'static, RailBook>,
    Res<'static, ById<UnitType, RailcarSpec>>,
    Res<'static, ById<UnitType, BodyForm>>,
    Res<'static, SimTick>,
);

/// What the strikes read: the railcars that roll on their rails; the units they may meet; the
/// targets, the grid of the bodies, and the books of the railcars, of their actions and of how the
/// units move.
type Strikes = (
    Query<
        'static,
        'static,
        (
            (Entity, &'static StableId, &'static OnRail, &'static RailRun),
            (&'static Position, &'static Body),
            (&'static UnitType, &'static Team, Option<&'static Owner>),
        ),
        (With<Rolling>, Without<Offstage>, Without<Dead>),
    >,
    Query<
        'static,
        'static,
        (
            (Option<&'static Team>, Option<&'static UnitTags>),
            (Option<&'static Body>, Option<&'static UnitType>),
            (Option<&'static OnRail>, Has<MoveStep>),
        ),
        (Without<Offstage>, Without<Dead>),
    >,
    Targets<'static, 'static>,
    UnitsNear<'static>,
    (
        Res<'static, ById<UnitType, RailcarSpec>>,
        Res<'static, ById<UnitType, UnitNavigationData>>,
        Res<'static, ActionBook>,
        Option<Res<'static, PathingGrid>>,
    ),
);

/// A railcar as the pass moves it: its run as the tick finds it, then as the tick leaves it, where
/// it stands by then, and whether it leaves the match, its whole line past the end of its rail.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Car {
    entity: Entity,
    on: OnRail,
    run: RailRun,
    stands: CarStands,
    ended: bool,
}

/// Where a railcar stands: its center, its facing and its body turned to it, none where its rail
/// gives it none, and whether it is off it.
#[derive(Debug, Clone, Copy)]
struct CarStands {
    center: Vec3,
    faces: Option<(Facing, Option<Body>)>,
    offstage: bool,
}

/// A strike the tick found: the railcar's cast, at the unit it strikes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Strike {
    cast: ActionCast,
    struck: StableId,
}

/// A unit that drives, pushed out of a railcar's body: to where it stands now.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Push {
    pushed: Entity,
    to: Vec3,
}

impl Railcars {
    /// Runs each living railcar a tick along its rail, each line of cars from its engine back: a
    /// car follows the one ahead while it lives, its front at that one's rear, and drives itself
    /// as its engine, or its friction, does else. A car takes its place on its rail, rolls while it
    /// has a step, and is out of sight where its rail says so; a line whose last car ends past
    /// its rail leaves the match whole (04-capabilities/navigation.md, A railcar's place is its
    /// distance along its rail).
    pub(crate) fn run(
        world: &mut World,
        runs: &mut SystemState<Runs>,
        (mut cars, mut gone): (Local<'_, Vec<Car>>, Local<'_, Vec<Entity>>),
    ) {
        cars.clear();
        let read = runs.get(world);
        let (units, rails, specs, bodies, tick) =
            read.expect("a match of railcars holds their books");
        let now = tick.start();
        let mut line_start = 0;
        cars.extend(units.iter().map(|((entity, &on, &run), ..)| Car {
            entity,
            on,
            run,
            stands: CarStands {
                center: Vec3::ZERO,
                faces: None,
                offstage: false,
            },
            ended: false,
        }));
        cars.sort_unstable_by_key(|car| (car.on.engine, car.on.place));
        for at in 0..cars.len() {
            let car = cars[at];
            let (_, &unit_type, tags) = units.get(car.entity).expect("a railcar read this tick");
            let spec = specs.get(unit_type).expect("a railcar's type is one");
            let line = rails.line(car.on.rail).expect("a railcar's rail is one");
            let ahead = at.checked_sub(1).map(|ahead| cars[ahead]);
            let ahead = ahead
                .filter(|&ahead| car.run.drive == RailDrive::Pulled && car.on.follows(ahead.on));
            let run = if let Some(Car { run, entity, .. }) = ahead {
                let (_, &ahead_type, _) = units.get(entity).expect("a railcar read this tick");
                let ahead = specs.get(ahead_type).expect("a railcar's type is one");
                RailRun {
                    front: run.front - ahead.length,
                    step: run.step,
                    drive: RailDrive::Pulled,
                }
            } else {
                line_start = at;
                let tags = tags.map_or(TagSet::NONE, |tags| tags.tags);
                let leaves = spec.engine.is_some_and(|engine| engine.leaves(tags));
                car.run.driven(spec, line, (now, leaves))
            };
            let rear = run.front - spec.length;
            let place = line.place(run.front, rear);
            let faces = place.facing.map(|facing| {
                let body = bodies.get(unit_type);
                (facing, body.map(|body| body.at(facing.degrees())))
            });
            cars[at].run = run;
            cars[at].stands = CarStands {
                center: place.center,
                faces,
                offstage: place.offstage,
            };
            let last = (cars.get(at + 1))
                .is_none_or(|next| next.run.drive != RailDrive::Pulled || !next.on.follows(car.on));
            if last && line.ended(rear) {
                for car in &mut cars[line_start..=at] {
                    car.ended = true;
                }
            }
        }
        gone.clear();
        gone.extend(cars.iter().filter(|car| car.ended).map(|car| car.entity));
        for car in cars.iter().filter(|car| !car.ended) {
            car.take_place(world);
        }
        world.remove_units(&gone);
    }

    /// Each railcar that rolls, after the units collided, meets the living units its body overlaps
    /// on a layer, but the cars of its own line: it runs the action of its first strike that
    /// selects one at its step, by how its team regards the unit's and the unit's tags, and pushes
    /// each that drives a quarter of the way out of its body, as `RailroadBehavior::onCollide`
    /// does. The casts go by the railcar's stable id, then the unit's, each in one call, the
    /// railcar acting and the unit reached (04-capabilities/navigation.md, A railcar strikes what
    /// its body meets).
    pub(crate) fn strike(
        world: &mut World,
        read: &mut SystemState<Strikes>,
        (mut strikes, mut pushes): (Local<'_, Vec<Strike>>, Local<'_, Vec<Push>>),
    ) {
        strikes.clear();
        pushes.clear();
        let read = read.get(world);
        let (cars, others, targets, near, (specs, navigation, actions, grid)) =
            read.expect("a match of railcars holds their books");
        let grid = grid.as_deref();
        for ((entity, &id, on, run), (position, body), (&unit_type, &team, owner)) in &cars {
            let spec = specs.get(unit_type).expect("a railcar's type is one");
            let at = position.get();
            let own = Placed::new(at, body.shape());
            let layers = PathingGrid::body_layers(grid, body, at);
            near.current().visit_near(at, body.shape().bound(), |near| {
                let Ok((
                    (Some(&theirs), their_tags),
                    (Some(their_body), Some(&their_type)),
                    (their_rail, walks),
                )) = others.get(near.key)
                else {
                    return ControlFlow::Continue(());
                };
                let other = near.body.position;
                let meets = near.key != entity
                    && their_rail.is_none_or(|theirs| theirs.engine != on.engine)
                    && layers.meets(PathingGrid::body_layers(grid, their_body, other))
                    && near.body.overlaps(own);
                if !meets {
                    return ControlFlow::Continue(());
                }
                let tags = their_tags.map_or(TagSet::NONE, |tags| tags.tags);
                let relation = targets.relation(team, theirs);
                let strike = spec
                    .strikes
                    .iter()
                    .find(|strike| run.step >= strike.step && strike.units.selects(relation, tags));
                if let Some(strike) = strike.filter(|_| targets.living_at(near.key).is_some()) {
                    let action = actions
                        .get(strike.action)
                        .expect("a strike's action is loaded");
                    strikes.push(Strike {
                        cast: ActionCast {
                            action: strike.action,
                            rank: Rank::FIRST,
                            caster: id,
                            allegiance: Allegiance {
                                team,
                                owner: owner.map(|owner| owner.player_slot()),
                            },
                            package: action.package,
                        },
                        struck: near.id,
                    });
                }
                let drives =
                    walks && UnitNavigationData::of(&navigation, their_type).gait == Gait::Drive;
                if let Some(radius) = their_body.radius().filter(|_| drives)
                    && let Some(out) = body.shape().push_out(at, other, radius)
                {
                    let part = |from: Num, to: Num| from + (to - from) / 4;
                    pushes.push(Push {
                        pushed: near.key,
                        to: Vec3::new(part(other.x, out.x), other.y, part(other.z, out.z)),
                    });
                }
                ControlFlow::Continue(())
            });
        }
        // Two cars may push one unit, each from where it stood, met in the world's order, which a
        // restored match does not keep: the place of the least `x`, then `z`, is taken.
        pushes.sort_unstable_by_key(|push| (push.pushed, push.to.x, push.to.z));
        pushes.dedup_by_key(|push| push.pushed);
        for push in &*pushes {
            let mut position = world
                .get_mut::<Position>(push.pushed)
                .expect("a unit a railcar meets stands");
            position.set_if_neq(Position::from(push.to));
        }
        if strikes.is_empty() {
            return;
        }
        strikes.sort_unstable_by_key(|strike| (strike.cast.caster, strike.struck));
        let now = world.resource::<SimTick>().start();
        world.script_batch(|batch| {
            let ctx = &batch.ctx().clone();
            for &Strike { cast, struck } in &*strikes {
                let reached = ActionTarget::Unit(struck);
                UnslottedCast { cast, reached, now }.run(batch, ctx);
            }
        });
    }
}

impl Car {
    /// Gives its unit the run, the place, the facing, the body and the marks the tick leaves it,
    /// each only as it changes, so a car that stands changes nothing.
    fn take_place(&self, world: &mut World) {
        let Self { run, stands, .. } = *self;
        let mut unit = world.entity_mut(self.entity);
        let mut held = unit.get_mut::<RailRun>().expect("a railcar runs");
        held.set_if_neq(run);
        let mut position = unit.get_mut::<Position>().expect("a railcar stands");
        position.set_if_neq(Position::from(stands.center));
        if let Some((facing, body)) = stands.faces {
            if let Some(mut faces) = unit.get_mut::<Facing>() {
                faces.set_if_neq(facing);
            }
            if let Some(body) = body.filter(|body| unit.get::<Body>() != Some(body)) {
                unit.insert(body);
            }
        }
        let rolls = run.step > Num::ZERO;
        if rolls != unit.contains::<Rolling>() {
            if rolls {
                unit.insert(Rolling);
            } else {
                unit.remove::<Rolling>();
            }
        }
        if stands.offstage != unit.contains::<Offstage>() {
            if stands.offstage {
                unit.insert(Offstage);
            } else {
                unit.remove::<Offstage>();
            }
        }
    }
}
