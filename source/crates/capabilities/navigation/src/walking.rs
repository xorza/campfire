use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Added, Changed, Has, With, Without};
use bevy_ecs::system::{Commands, Local, Query, Res};
use campfire_actions::ActionProgress;
use campfire_declarations::ById;
use campfire_deliveries::DashDelivering;
use campfire_math::{Direction, Num, Vec3};
use campfire_players::OnMatch;
use campfire_sim::{Position, SimTick, StableId};
use campfire_units::{
    AccelStep, AtWork, Body, Dead, Destination, DriveSet, Facing, FlightGoal, ForcedMove, Leaving,
    MapBook, MoveStep, OnWings, StatusTags, TurnStep, WalkPace,
};
use campfire_values::{Block, Motion, Relations, TagSet, Team, UnitTags, UnitType};

use crate::arrived_at::ArrivedAt;
use crate::aside_depth::AsideDepth;
use crate::blocking::{Blocker, Blocking, Brake, Going};
use crate::body_index::BodyIndex;
use crate::braked_step::{Braked, BrakedStep};
use crate::crowd_book::CrowdBook;
use crate::crush_spec::CrushSpec;
use crate::footing::Footing;
use crate::hemmed::Hemmed;
use crate::movement_model::MovementModel;
use crate::pathing_grid::PathingGrid;
use crate::progress::Progress;
use crate::route::{RouteMut, RouteMutItem};
use crate::route_planner::Walkable;
use crate::segment::Segment;
use crate::trampler::Trampler;
use crate::turning::Turning;
use crate::unit_navigation_data::UnitNavigationData;
use crate::walker::Walker;
use crate::zero_hour::zero_hour_drive::ZeroHourDrive;
use crate::zero_hour::zero_hour_driver::ZeroHourDriver;
use crate::zero_hour::zero_hour_mover::Stance;

/// The walkers' moves: a step a tick along their routes, kept in the bounds, and what the passes
/// of a walker's tick ask alike of a unit: whether it walks, is held, or is firm.
#[derive(Debug)]
pub struct Walking;

impl Walking {
    /// Makes each unit that died since the last Move stage forget where it walked to, and ends its
    /// forced move. No order reaches a dead unit, so it walks nowhere until it lives again.
    pub(super) fn forget_dead(
        mut forced: Query<'_, '_, Entity, (Added<Dead>, With<ForcedMove>)>,
        mut units: Query<
            '_,
            '_,
            (&mut Destination, RouteMut, &mut Progress, &mut Hemmed),
            Added<Dead>,
        >,
        mut commands: Commands<'_, '_>,
    ) {
        for entity in &mut forced {
            commands
                .entity(entity)
                .remove::<(ForcedMove, DashDelivering)>();
        }
        for (mut destination, mut route, mut progress, mut hemmed) in &mut units {
            Hemmed::free(&mut hemmed);
            if destination.get().is_some() {
                Destination::route_to(&mut destination, None);
            }
            if route.goal().is_some() {
                route.clear();
                progress.restart();
            }
        }
    }

    /// Walks each living unit along its route by its type's movement model
    /// (04-capabilities/navigation.md, A type moves by its movement model): a step a tick, or a
    /// drive of Zero Hour's locomotor. Past the last waypoint it has arrived, and drops its
    /// destination, notes its goal as the one it arrived at, and drops its route when the route
    /// reached the goal: one that ends short stays, arrived short, so an order that sends the unit
    /// there again plans nothing, and a step aside that ends short where it began leaves its unit
    /// hemmed in. A unit that walks has arrived at no goal. A unit whose route waits for the
    /// planner walks the one it has, if any. One its tags or a forced move stop keeps both, and a
    /// mover stops.
    ///
    /// A step walker first turns toward its leg's way, at its turn step, or at once with none, and
    /// stands this tick unless it then faces within `Facing::WITHIN` of the way
    /// (04-capabilities/navigation.md, A walker faces its leg and turns at its turn rate).
    ///
    /// Each walker brakes behind the unit that blocks it, as `Blocking::brake` says, reading the
    /// units as they stood when the stage started, into `blocking`, a buffer it keeps: a step
    /// walker's step and a mover's speed are cut to what the brake lets it take. One that yields
    /// to a walker head on steps aside to the right of its way by the two radii, by a waypoint put
    /// at the head of its route, or to the left where the walls or a static body leave no room
    /// there (04-capabilities/navigation.md, A head-on block steps the lower priority aside). Each
    /// walker's `BrakedStep` takes the step its brake let it take. A predicting client brakes its
    /// units behind its own alone, as a unit it holds stands where the server last had it.
    pub(super) fn move_units(
        (models, grid, statics, navigation, crowd): (
            Res<'_, ById<UnitType, MovementModel>>,
            Option<Res<'_, PathingGrid>>,
            Res<'_, BodyIndex>,
            Res<'_, ById<UnitType, UnitNavigationData>>,
            Res<'_, CrowdBook>,
        ),
        mut units: Query<
            '_,
            '_,
            (
                (&StableId, &mut Position, &mut Facing),
                (Option<&StatusTags>, Option<&FlightGoal>),
                &mut Destination,
                RouteMut,
                (&mut Progress, &mut ArrivedAt, &mut AsideDepth, &mut Hemmed),
                (&MoveStep, Option<&TurnStep>, Option<&AccelStep>, &WalkPace),
                (
                    &UnitType,
                    Option<&Body>,
                    Option<(&mut ZeroHourDrive, &mut Turning)>,
                    (Has<Trampler>, Option<&Footing>),
                ),
                (Option<&UnitTags>, Option<&Team>, &Leaving),
                &mut BrakedStep,
                Has<ForcedMove>,
            ),
            Without<Dead>,
        >,
        mut blocking: Local<'_, Blocking>,
        tick: Res<'_, SimTick>,
        (crushers, relations): (
            Res<'_, ById<UnitType, CrushSpec>>,
            OnMatch<'_, '_, Relations>,
        ),
    ) {
        let read = units.iter().filter_map(
            |(
                (&id, position, facing),
                (status, goal),
                destination,
                route,
                _,
                (step, _, _, pace),
                (&unit_type, body, drive, _),
                (tags, team, leaving),
                last,
                forced,
            )| {
                // A unit a forced move moves passes through the others.
                if forced {
                    return None;
                }
                let walks =
                    !Self::held(status, goal) && Self::walks(Some(destination), tags, Motion::Own);
                let model = MovementModel::of(&models, unit_type);
                let way = walks
                    .then(|| Self::going(&model, position.get(), *facing, route.read().ahead()))
                    .flatten()
                    .map(|going| going.way);
                let full = pace.step(destination.goal(), step.get());
                let pace = match drive {
                    Some((drive, _)) => drive.speed(),
                    None => last.get().map_or(full, |braked| braked.min(full)),
                };
                let data = UnitNavigationData::of(&navigation, unit_type);
                Some(Blocker {
                    id,
                    position: position.get(),
                    radius: body?.shape().bound(),
                    layers: PathingGrid::body_layers(grid.as_deref(), body?, position.get()),
                    team: team.copied(),
                    way,
                    pace,
                    leaving: leaving.walks_out(),
                    passing: crowd.passes(body?.layer(), tags),
                    weight: data.weight,
                    ignores: destination.unit().or_else(|| leaving.container()),
                    stepping: crowd.crossing.stepping(data.gait, *facing),
                    crush: crushers.get(unit_type).map(|crush| crush.crushes),
                    tags: tags.map_or(TagSet::NONE, |tags| tags.tags),
                })
            },
        );
        blocking.read(read, &relations.get());
        for (
            (&id, mut position, mut facing),
            (status, goal),
            mut destination,
            mut route,
            (mut progress, mut arrived, mut depth, mut hemmed),
            (step, turn, accel, pace),
            (unit_type, body, drive, (tramples, footing)),
            (tags, ..),
            mut last,
            forced,
        ) in &mut units
        {
            let at = position.get();
            let held = Self::held(status, goal);
            if held || !Self::walks(Some(&destination), tags, Motion::of(forced)) {
                if let Some((mut drive, mut turning)) = drive {
                    // A mover its own drive moves holds its place as its locomotor does, one its
                    // wings fly keeps its drive for them, and one held or forced stops.
                    let mut state = *drive;
                    match MovementModel::of(&models, *unit_type) {
                        _ if OnWings::holds(status) => {}
                        MovementModel::ZeroHour(mover) if !held && !forced => {
                            let mover = mover.by(DriveSet::of(status));
                            let mut stance = Stance {
                                at,
                                facing: *facing,
                                turning: *turning,
                            };
                            let accel = accel.map_or(Num::MAX, |accel| accel.get());
                            mover.maintain(accel, &mut stance, &mut state);
                            facing.set_if_neq(stance.facing);
                            turning.set_if_neq(stance.turning);
                            position.set_if_neq(Position::from(stance.at));
                        }
                        MovementModel::ZeroHour(_) | MovementModel::Step => state = state.stopped(),
                    }
                    drive.set_if_neq(state);
                }
                BrakedStep::set(&mut last, None);
                continue;
            }
            ArrivedAt::set(&mut arrived, None);
            let model = MovementModel::of(&models, *unit_type);
            // A walk at a pace takes it for its step (04-capabilities/control.md, A formation keeps
            // its offsets at its slowest pace).
            let full = pace.step(destination.goal(), step.get());
            let brake = Self::going(&model, at, *facing, route.read().ahead())
                .map(|way| (blocking.brake(id, &way, full), way));
            if let Some((
                Brake {
                    aside: Some(aside), ..
                },
                Going { way, .. },
            )) = brake
            {
                let walker = Walker::walking(body, tramples, footing);
                let free = |to: Vec3| {
                    grid.as_deref().is_none_or(|grid| {
                        let walkable = Walkable::of(grid.clearance(walker), &statics);
                        !walkable.blocks(Segment::new(at, to))
                    })
                };
                let bits = |along: i128| Num::from_bits(i64::try_from(along).expect("a reach"));
                let side =
                    |turn: [i128; 2]| at + Vec3::new(bits(turn[0]), Num::ZERO, bits(turn[1]));
                let right = way.turned().scaled_away(i128::from(aside.to_bits()));
                let [right, left] = [right, right.map(|along| -along)].map(side);
                if let Some(to) = [right, left].into_iter().find(|&to| free(to)) {
                    route.splice(at, &[to], 0, route.is_reached());
                }
            }
            let braked = brake.and_then(|(brake, _)| brake.step);
            let allowed = braked.map_or(full, |braked| braked.step.min(full));
            let at = match model {
                MovementModel::Step => {
                    if let Some(way) = route.read().way() {
                        let turned = facing.toward(way, turn.copied());
                        facing.set_if_neq(turned.facing);
                        if !turned.faces {
                            BrakedStep::set(&mut last, Some(Braked::to(Num::ZERO)));
                            continue;
                        }
                    }
                    Self::step(&mut route, &mut progress, at, allowed)
                }
                MovementModel::ZeroHour(mover) => {
                    let (mut drive, mut turning) =
                        drive.expect("a walker of a Zero Hour locomotor carries its drive");
                    let clearance = grid
                        .as_deref()
                        .map(|grid| grid.clearance(Walker::walking(body, tramples, footing)));
                    let mover = mover.by(DriveSet::of(status));
                    let mut driver = ZeroHourDriver {
                        mover: &mover,
                        speed: allowed,
                        top: full,
                        turn: turn.copied(),
                        accel: accel.copied(),
                        stance: Stance {
                            at,
                            facing: *facing,
                            turning: *turning,
                        },
                        state: *drive,
                    };
                    driver.follow(&mut route, &mut progress, |point| {
                        clearance.is_none_or(|clearance| !clearance.walled_at(point))
                    });
                    let ZeroHourDriver { stance, state, .. } = driver;
                    drive.set_if_neq(state);
                    turning.set_if_neq(stance.turning);
                    facing.set_if_neq(stance.facing);
                    stance.at
                }
            };
            BrakedStep::set(&mut last, braked);
            position.set_if_neq(Position::from(at));
            if let Some(end) = route.end_walk(&mut destination, &mut arrived, &mut progress) {
                // A step aside that ends short of its place where it began found no place it
                // reaches, so its unit is firm, as one whose search found none, and the walker
                // that moved it asks it no more; one that went on its way and ends short is asked
                // again from there (04-capabilities/navigation.md, A friend that cannot yield is
                // firm, and a stuck walker's route walls it).
                if !end.reached && depth.went_nowhere(at, full) {
                    Hemmed::mark(&mut hemmed, tick.start());
                }
                AsideDepth::set(&mut depth, AsideDepth::default());
            }
        }
    }

    /// The way a walker of `model` at `at`, facing `facing`, goes this tick along the waypoints
    /// `ahead`: a step walker's toward its next waypoint, as far as it, as its step goes, and a
    /// mover's along its facing, as its locomotor drives it; none for one with no waypoint ahead,
    /// or on it.
    pub(crate) fn going(
        model: &MovementModel,
        at: Vec3,
        facing: Facing,
        ahead: &[Vec3],
    ) -> Option<Going> {
        let next = ahead.first()?;
        match model {
            MovementModel::Step => {
                let off = at.ground_offset(*next);
                let way = Direction::of([off.x, off.z].map(|along| i128::from(along.to_bits())))?;
                let leg = Num::from_bits(i64::try_from(way.length()).expect("a leg's length"));
                Some(Going {
                    way,
                    leg: Some(leg),
                })
            }
            MovementModel::ZeroHour(_) => Some(Going {
                way: Self::way(facing)?,
                leg: None,
            }),
        }
    }

    /// Where a step walker at `at` walks along `route` with `left` meters of its step: past each
    /// waypoint it reaches, on to the next with the rest of its step, in the plane at its height,
    /// which its flight or its deck alone writes (04-capabilities/navigation.md, A flier walks in
    /// the plane; 04-capabilities/navigation.md, A walker on a deck stands at its height).
    fn step(
        route: &mut RouteMutItem<'_, '_>,
        progress: &mut Progress,
        mut at: Vec3,
        mut left: Num,
    ) -> Vec3 {
        while let Some(&waypoint) = route.read().ahead().first() {
            let waypoint = Vec3::new(waypoint.x, at.y, waypoint.z);
            if !at.within(waypoint, left) {
                return at.step_toward(waypoint, left);
            }
            left -= at.distance(waypoint);
            at = waypoint;
            route.advance();
            progress.restart();
        }
        at
    }

    /// Whether a unit is firm, with `progress`, `at_work`, `tags` and `hemmed`: it has an action
    /// under way or a target to attack, it works, its tags root it, or it found no place to step
    /// aside to of late, `hemmed`, as no push or step aside moves such a unit, as Zero Hour's
    /// `moveAllies` leaves a busy ally and StarCraft II's hold position stays
    /// (04-capabilities/navigation.md, Who may move whom is the game's;
    /// 04-capabilities/navigation.md, A friend that cannot yield is firm, and a stuck walker's
    /// route walls it).
    pub(crate) fn firm(
        progress: Option<&ActionProgress>,
        at_work: Option<&AtWork>,
        tags: Option<&UnitTags>,
        hemmed: bool,
    ) -> bool {
        progress.is_some_and(|progress| {
            progress.in_progress().is_some() || progress.attack_target().is_some()
        }) || at_work.is_some_and(|at_work| at_work.stationed())
            || tags.is_some_and(|tags| tags.blocks(Motion::Own, Block::Move))
            || hemmed
    }

    /// The way `facing` points on the ground plane, in bits along x and z.
    pub(crate) fn way(facing: Facing) -> Option<Direction<2>> {
        Direction::of(facing.way().map(|axis| i128::from(axis.to_bits())))
    }

    /// Whether a unit's own walk leaves it be: one on wings in the air, which its wings fly, or a
    /// flier its airfield holds on the ground, which moves only as it is forced
    /// (04-capabilities/navigation.md, A jet flies on wings; 04-capabilities/airfields.md, A jet
    /// takes off and lands on its runway).
    pub(crate) fn held(status: Option<&StatusTags>, goal: Option<&FlightGoal>) -> bool {
        OnWings::holds(status) || goal.is_some_and(|goal| goal.held())
    }

    /// Whether a unit walks this tick: it has a destination, and neither its tags nor its `motion`,
    /// when forced, stop it. One they stop stands, to the units round it as to itself.
    pub(crate) fn walks(
        destination: Option<&Destination>,
        tags: Option<&UnitTags>,
        motion: Motion,
    ) -> bool {
        destination.is_some_and(|destination| destination.get().is_some())
            && !tags
                .copied()
                .unwrap_or_default()
                .blocks(motion, Block::Move)
    }

    /// Clamps each unit that walks into the bounds: those whose place changed since the last run,
    /// as a place comes with each unit, spawned or restored, and the bounds, a book's, never
    /// change; a unit already within them does not change.
    pub(super) fn keep_in_bounds(
        map: Res<'_, MapBook>,
        mut units: Query<'_, '_, &mut Position, (With<MoveStep>, Changed<Position>)>,
    ) {
        for mut position in &mut units {
            position.set_if_neq(Position::from(map.bounds.clamp(position.get())));
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_math::Num;
    use campfire_units::Facing;

    use crate::walking::Walking;

    #[test]
    fn a_facing_points_from_x_towards_minus_z() {
        // A meter along the way a unit faces lies a meter along its way, as `Facing::along`
        // reads the way back: 0° along +x, 90° along −z, 180° along −x.
        let meter = i128::from(Num::ONE.to_bits());
        for (degrees, off) in [(0, [meter, 0]), (90, [0, -meter]), (180, [-meter, 0])] {
            let way = Walking::way(Facing::of(Num::int(degrees))).unwrap();
            assert_eq!(way.along(off), meter, "{degrees}");
        }
    }
}
