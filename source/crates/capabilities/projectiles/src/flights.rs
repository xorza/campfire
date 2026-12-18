use std::ops::ControlFlow;

use bevy_ecs::change_detection::Mut;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::Allow;
use bevy_ecs::system::Query;
use campfire_actions::{Reached, Targets};
use campfire_common::{PlayerSlot, StableNumber};
use campfire_deliveries::{AttackShot, Delivered, DeliveredPayload, Delivering, DeliveryQueue};
use campfire_geometry::{BodyGrid, Metric, Placed, Shape, Volume};
use campfire_math::{Distance, Num, Vec3};
use campfire_names::{Filter, Filters};
use campfire_sim::{Position, StableId, Unpredicted};
use campfire_units::AimOffset;
use campfire_values::{Allegiance, Hit, Team};

use crate::curve::Curve;
use crate::flight_state::{
    CurveState, FallState, FlightState, HomingState, LineState, SteeredMotion, SteeredState,
};
use crate::projectile::{Flight, Payload, Projectile};
use crate::projectile_spec::{ProjectileSpec, SteerTurnSpec, StraightSpec};
use crate::struck_units::{Struck, StruckUnits};

/// The flights of a tick: where their hits and ends go, the units each line struck while it
/// flies, which a new hit alone marks changed, the bodies a line or a curve may meet, indexed as
/// the stage began, where shots at each unit aim, and a scratch list of the units a line's step
/// meets, by share of the step.
#[derive(Debug)]
pub(crate) struct TickFlights<'a> {
    pub(crate) deliveries: &'a mut DeliveryQueue,
    pub(crate) struck: Mut<'a, StruckUnits>,
    /// The units near, when a line or a curve flies.
    pub(crate) grid: Option<&'a BodyGrid<Entity, StableId>>,
    pub(crate) offsets: &'a AimOffsets<'a, 'a>,
    pub(crate) met: &'a mut Vec<(Num, StableId)>,
}

/// Where shots at each unit aim, a client's unpredicted units among them.
pub(crate) type AimOffsets<'w, 's> = Query<'w, 's, &'static AimOffset, Allow<Unpredicted>>;

/// Whether a flight aimed at `aimed` passes the unit `id` of `entity`, as one whose shots miss it
/// and that it did not aim at, as Zero Hour's projectile collides with a jet whose sneaky offset
/// holds only when it is its intended victim (04-capabilities/combat.md, A shot at an attacking jet
/// aims behind it).
fn passes(
    offsets: &AimOffsets<'_, '_>,
    entity: Entity,
    id: StableId,
    aimed: Option<StableId>,
) -> bool {
    aimed != Some(id) && offsets.get(entity).is_ok_and(|offset| offset.misses())
}

/// A homing flight as its step reads it: the unit it homes on, and its state.
#[derive(Debug)]
pub(crate) struct Homing<'a> {
    target: StableId,
    state: &'a mut HomingState,
}

/// A curve a projectile flies: its first control point as it launched, the unit it aimed at, if
/// one, its count of points, and its state.
#[derive(Debug)]
pub(crate) struct CurveFlight<'a> {
    from: Vec3,
    aimed: Option<StableId>,
    points: u32,
    state: &'a mut CurveState,
}

/// A steered flight as its step reads it: the unit it aimed at, if one, whether it tracks it, the
/// point in space it flies to when it tracks none, and its state.
#[derive(Debug)]
pub(crate) struct SteeredFlight<'a> {
    aimed: Option<StableId>,
    tracks: bool,
    to: Vec3,
    state: &'a mut SteeredState,
}

/// A fall as its step reads it: the position it fell from, the unit it aimed at, if one, and its
/// state.
#[derive(Debug)]
pub(crate) struct FallFlight<'a> {
    from: Vec3,
    aimed: Option<StableId>,
    state: &'a mut FallState,
}

/// A curve projectile's sphere where it stands: of radius `half` at the point in space `point`,
/// of a projectile of `team` from `source`, aimed at `aimed`, which meets what `hits` selects.
#[derive(Debug, Clone, Copy)]
struct Sphere<'a> {
    point: Vec3,
    half: Distance,
    team: Team,
    source: StableId,
    aimed: Option<StableId>,
    hits: &'a Filters,
}

/// A projectile as it reaches a unit or its end: itself, its team, its player, and whether a
/// decoy left it harmless.
#[derive(Debug, Clone, Copy)]
struct Fired<'a> {
    projectile: &'a Projectile,
    team: Team,
    owner: Option<PlayerSlot>,
    harmless: bool,
}

/// A line a projectile flies: its origin, its unit direction and its range, the unit its action
/// aimed at, which its hits and its end name as their action's target, and its state.
#[derive(Debug)]
pub(crate) struct Line<'a> {
    from: Vec3,
    direction: Vec3,
    range: Num,
    aimed: Option<StableId>,
    state: &'a mut LineState,
}

/// A projectile in flight this tick: its stable id, its team and its player, its type's spec,
/// where it is, itself, and whether a decoy left it harmless.
#[derive(Debug)]
pub(crate) struct Aloft<'a> {
    pub id: StableId,
    pub team: Team,
    pub owner: Option<PlayerSlot>,
    pub(crate) spec: &'a ProjectileSpec,
    pub(crate) position: &'a mut Position,
    pub(crate) projectile: &'a Projectile,
    pub(crate) harmless: bool,
}

impl Aloft<'_> {
    /// What its hits are kept by: its cast for a type that strikes a unit once a cast, or
    /// itself.
    pub(crate) const fn strikes_by(&self) -> StableId {
        match self.projectile.payload() {
            Payload::Action { group, .. }
                if matches!(
                    self.spec.straight(),
                    Some(StraightSpec {
                        once_per_cast: true,
                        ..
                    })
                ) =>
            {
                group
            }
            _ => self.id,
        }
    }
}

impl TickFlights<'_> {
    /// Flies `aloft` a step; whether it ended. A homing one flies towards its target's position
    /// now, and hits it where its step ends when its body, of half its width, then reaches the
    /// target's; one whose target is dead, gone, no target or lost to a teleport ends without a
    /// hit. One along a line
    /// hits each unit its type's `hits` selects whose body comes within half its width of this
    /// tick's path, in the order of the point of the path nearest each, then by stable id, each
    /// unit once, and once a cast for a type that says so; it ends at its first hit when its type
    /// stops on one, and at the end of its range. One on a curve flies as `curve` says, a steered
    /// one as `steered` says, and a fall as `fall` says.
    pub(crate) fn fly(
        &mut self,
        targets: &Targets<'_, '_>,
        aloft: Aloft<'_>,
        state: &mut FlightState,
    ) -> bool {
        match (aloft.projectile.flight(), state) {
            (Flight::Homing { target }, FlightState::Homing(state)) => {
                self.homing(targets, aloft, Homing { target, state })
            }
            (
                Flight::Steered {
                    aimed, tracks, to, ..
                },
                FlightState::Steered(state),
            ) => {
                let steered = SteeredFlight {
                    aimed,
                    tracks,
                    to,
                    state,
                };
                self.steered(targets, aloft, steered)
            }
            (
                Flight::Curve {
                    from,
                    aimed,
                    points,
                    ..
                },
                FlightState::Curve(state),
            ) => {
                let curve = CurveFlight {
                    from,
                    aimed,
                    points,
                    state,
                };
                self.curve(targets, aloft, curve)
            }
            (
                Flight::Line {
                    from,
                    direction,
                    range,
                    aimed,
                },
                FlightState::Line(state),
            ) => {
                let line = Line {
                    from,
                    direction,
                    range,
                    aimed,
                    state,
                };
                self.line(targets, aloft, line)
            }
            (Flight::Fall { from, aimed, .. }, FlightState::Fall(state)) => {
                let fall = FallFlight { from, aimed, state };
                self.fall(targets, aloft, fall)
            }
            (
                Flight::Homing { .. }
                | Flight::Steered { .. }
                | Flight::Curve { .. }
                | Flight::Line { .. }
                | Flight::Fall { .. },
                _,
            ) => unreachable!("a flight's state is of its kind, as its launch makes it"),
        }
    }

    fn homing(
        &mut self,
        targets: &Targets<'_, '_>,
        aloft: Aloft<'_>,
        Homing { target, state }: Homing<'_>,
    ) -> bool {
        let Aloft {
            id,
            team,
            owner,
            spec,
            position,
            projectile,
            harmless,
        } = aloft;
        let fired = Fired {
            projectile,
            team,
            owner,
            harmless,
        };
        let HomingState { flown, lost } = *state;
        let from = *position;
        let Some(unit) = targets.target(target).filter(|_| !lost) else {
            let hit = Hit {
                delivery: Some(id.into()),
                target: Some(target.into()),
                position: from.get(),
                distance: flown.get(),
                direction: None,
            };
            self.reach(fired, Reached::End, hit);
            return true;
        };
        let metric = targets.metric();
        let moved = metric.step_toward(from.get(), unit.position, spec.speed);
        let offset = metric.offset(from.get(), moved);
        let flown = flown.get() + offset.length();
        if !metric.reaches(
            Placed::new(moved, Shape::Circle(spec.half_width)),
            Distance::ZERO,
            Placed::new(unit.position, unit.shape),
        ) {
            *position = Position::from(moved);
            state.flown = Distance::new(flown).expect("a flight flies on");
            return false;
        }
        let hit = Hit {
            delivery: Some(id.into()),
            target: Some(target.into()),
            position: moved,
            distance: flown,
            direction: offset.normalized(),
        };
        self.end_on(fired, targets, target, hit);
        true
    }

    /// Flies `aloft` a step along `line`, on from the meters of its range it flew, to its place
    /// on the line from the line's origin.
    fn line(&mut self, targets: &Targets<'_, '_>, aloft: Aloft<'_>, line: Line<'_>) -> bool {
        let by = aloft.strikes_by();
        let Line {
            from: origin,
            direction,
            range,
            aimed,
            state,
        } = line;
        let Aloft {
            id,
            team,
            owner,
            spec,
            position,
            projectile,
            harmless,
        } = aloft;
        let fired = Fired {
            projectile,
            team,
            owner,
            harmless,
        };
        let flown = state.flown.get();
        let from = *position;
        let step = spec.speed.min(range - flown);
        let line = |position, distance| Hit {
            delivery: Some(id.into()),
            target: aimed.map(StableNumber::from),
            position,
            distance,
            direction: Some(direction),
        };
        let along = |distance: Num| {
            let offset = direction.checked_mul(distance)?;
            origin.checked_add(offset)
        };
        let to = along(flown + step);
        let Some(to) = to.filter(|&to| to.within_bound()) else {
            self.reach(fired, Reached::End, line(from.get(), flown));
            return true;
        };
        let metric = targets.metric();
        self.met.clear();
        if !spec.hits.is_empty() {
            let hits = &spec.hits;
            let (start, end) = (from.get(), to);
            let half = spec.half_width.get();
            let low = [start.x.min(end.x), start.z.min(end.z)]
                .map(|axis| axis.checked_sub(half).unwrap_or(Num::MIN));
            let high = [start.x.max(end.x), start.z.max(end.z)]
                .map(|axis| axis.checked_add(half).unwrap_or(Num::MAX));
            let (met, struck, offsets) = (&mut *self.met, &*self.struck, self.offsets);
            let grid = self.grid.expect("a line finds the units near");
            grid.visit(low, high, |body| {
                let Some(unit) = targets.target_at(body.key) else {
                    return ControlFlow::Continue(());
                };
                let selects = hits.selects(targets.relation(team, unit.team), unit.tags);
                let passes = passes(offsets, body.key, unit.id, aimed);
                if !selects || passes || struck.contains(Struck { by, id: unit.id }) {
                    return ControlFlow::Continue(());
                }
                if let Some(place) =
                    metric.meets(from.get(), to, Placed::new(unit.position, unit.shape), half)
                {
                    met.push((place, unit.id));
                }
                ControlFlow::Continue(())
            });
        }
        // The places along the step order where it meets each unit, to the nearest bit, then the
        // unit's id. A place lies on the step as its end was rounded, so within a bit or two of
        // the step's length, and stops there.
        self.met.sort_unstable();
        for at in 0..self.met.len() {
            let (place, struck) = self.met[at];
            let travelled = place.min(step);
            let position = along(flown + travelled).expect("a point of a step within the bound");
            let hit = line(position, flown + travelled);
            self.struck.insert(Struck { by, id: struck });
            self.reach(fired, Reached::Hit(struck), hit);
            if spec.straight().is_some_and(|straight| straight.stop_on_hit) {
                self.reach(fired, Reached::End, hit);
                return true;
            }
        }
        *position = Position::from(to);
        state.flown = Distance::new(flown + step).expect("a flight flies on");
        if flown + step < range {
            return false;
        }
        self.reach(fired, Reached::End, line(to, range));
        true
    }

    /// Flies `aloft` to its curve's next point (04-capabilities/actions.md, A projectile may fly a
    /// curve; 04-capabilities/actions.md, A curve meets units by its point). It ends where it is in
    /// the tick after its last point, and as its life passes. Before its step, when it aimed at a
    /// unit that lives and whose center lies more than √0.1 m from its end, its end moves toward
    /// that center by at most its type's `follow`, with its count of points kept. At its point, its
    /// sphere of half its width meets the volumes of the living units its type's `hits` selects,
    /// and of the unit it aimed at, never its source's: the one of the lowest stable id is its hit,
    /// and it ends there. One that falls through a deck stops on it, and ends there if it hits no
    /// unit (04-capabilities/combat.md, A shot meets the deck over its point).
    fn curve(
        &mut self,
        targets: &Targets<'_, '_>,
        aloft: Aloft<'_>,
        CurveFlight {
            from,
            aimed,
            points,
            state,
        }: CurveFlight<'_>,
    ) -> bool {
        let Aloft {
            id,
            team,
            owner,
            spec,
            position,
            projectile,
            harmless,
        } = aloft;
        let fired = Fired {
            projectile,
            team,
            owner,
            harmless,
        };
        let CurveState {
            flown,
            steps,
            mut end,
        } = *state;
        let flown = flown.get();
        let shape = spec.curve().expect("a curve's type has a curve");
        let ground = targets.ground();
        let hit = |position, distance, direction| Hit {
            delivery: Some(id.into()),
            target: aimed.map(StableNumber::from),
            position,
            distance,
            direction,
        };
        // Its life counts from its launch, the tick before its first point.
        let lived = u64::from(steps) + 1;
        if steps >= points || shape.life.is_some_and(|life| lived >= life.get()) {
            self.reach(fired, Reached::End, hit(position.get(), flown, None));
            return true;
        }
        let aimed_center = aimed
            .and_then(|aimed| targets.volume_of(aimed))
            .map(|volume| volume.center());
        if let Some(center) = aimed_center
            && shape.follow > Num::ZERO
            // More than √0.1 m away: 10 · d² past 1 m² in bits, 2⁴⁸.
            && 10 * (center - end).length_squared_bits() > 1 << 48
        {
            end = end.step_toward(center, shape.follow);
        }
        let curve = Curve::new(from, end, &shape, ground.highest_along(from, end));
        let point = curve.point(steps, points);
        let here = ground.point(position.get());
        let decked = targets.decks().fallen_through(here, point);
        let point = decked.unwrap_or(point);
        let moved = ground.position(point);
        if !moved.within_bound() {
            self.reach(fired, Reached::End, hit(position.get(), flown, None));
            return true;
        }
        let step = point - here;
        let flown = flown + step.length();
        *position = Position::from(moved);
        *state = CurveState {
            flown: Distance::new(flown).expect("a flight flies on"),
            steps: steps + 1,
            end,
        };
        let sphere = Sphere {
            point,
            half: spec.half_width.into(),
            team,
            source: projectile.source(),
            aimed,
            hits: &spec.hits,
        };
        let hit = hit(moved, flown, step.normalized());
        if let Some(met) = self.met(targets, sphere) {
            self.end_on(fired, targets, met, hit);
            return true;
        }
        if decked.is_some() {
            self.reach(fired, Reached::End, hit);
            return true;
        }
        false
    }

    /// Flies `aloft` a step of its steer (04-capabilities/actions.md, A projectile may be steered).
    /// It ends with no hit when the unit it tracks lives no more or a teleport lost it. Until its
    /// ignition it coasts along its heading at its launch speed, inert, as Zero Hour's missile in
    /// its `LAUNCH` state (04-capabilities/actions.md, A steered flight may coast before it
    /// ignites). As its fuel from its ignition runs out, if it has one, it ends where it stands,
    /// or, of a steer that falls, falls from where it stood along its last step's velocity by its
    /// gravity, each point computed from that start (04-capabilities/actions.md, A steered flight
    /// may fall). Else its speed gains its acceleration up to its type's speed. Within its lock of
    /// its goal on the ground, its tracked unit's center, or within its point's lock of its point,
    /// it steps straight at it; else it turns toward its goal, raised to its cruise height over the
    /// goal's ground until its dive, by at most its turn, none within its straight run, and steps
    /// along its heading. One that thrusts instead thrusts along its heading within its straight
    /// run, and past it toward the way that reaches its aim from its velocity and its next tick's
    /// gravity, as `thrust_way` finds it, no further than its thrust's angle from its heading,
    /// which turns along its velocity, as `MissileAIUpdate` turns its missile at no rate in its
    /// `ATTACK_NOTURN` and at any in its `ATTACK`; its velocity gains its thrust times its
    /// acceleration less itself times its damping and its gravity, as `moveTowardsPositionThrust`
    /// and `PhysicsBehavior` drive a missile, and within its lock it steps at its velocity's
    /// length, at least its thrust's lock speed, as a braking projectile cheats
    /// (04-capabilities/actions.md, A missile thrusts). It ends where it leaves the world's bound,
    /// or meets the ground of a planar map. At its point, unless it coasts, its sphere of half its
    /// width meets the volumes of the living units its type's `hits` selects, and of the unit it
    /// aimed at, never its source's (04-capabilities/actions.md, A steered flight meets the units
    /// on its way): the one of the lowest stable id is its hit, and it ends there; one that tracks
    /// no unit ends at its point, unless it falls. One that falls through a deck, unless it coasts,
    /// stops and ends on it, as a curve does.
    fn steered(
        &mut self,
        targets: &Targets<'_, '_>,
        aloft: Aloft<'_>,
        SteeredFlight {
            aimed,
            tracks,
            to,
            state,
        }: SteeredFlight<'_>,
    ) -> bool {
        let tracked = aimed.filter(|_| tracks);
        let Aloft {
            id,
            team,
            owner,
            spec,
            position,
            projectile,
            harmless,
        } = aloft;
        let fired = Fired {
            projectile,
            team,
            owner,
            harmless,
        };
        let SteeredState {
            flown,
            steps,
            motion,
            heading,
            lost,
            fell_from,
        } = *state;
        let flown = flown.get();
        let steer = spec.steer().expect("a steered type has a steer");
        let ground = targets.ground();
        let hit = |position, distance, direction| Hit {
            delivery: Some(id.into()),
            target: aimed.map(StableNumber::from),
            position,
            distance,
            direction,
        };
        let (goal, lock) = match tracked {
            Some(target) => (
                targets
                    .volume_of(target)
                    .filter(|_| !lost)
                    .map(|volume| volume.center()),
                steer.lock,
            ),
            None => (Some(to), steer.point_lock),
        };
        let Some(goal) = goal else {
            self.reach(fired, Reached::End, hit(position.get(), flown, None));
            return true;
        };
        let here = ground.point(position.get());
        let ticks = u64::from(steps);
        let ignition = steer.ignition.get();
        let burnt = steer.fuel.map(|fuel| ignition + fuel.get());
        let coasts = ticks < ignition;
        let velocity = motion.velocity(heading);
        let (point, motion, heading, fell_from) = if coasts {
            (here + velocity, motion, heading, None)
        } else if let Some(burnt) = burnt.filter(|&burnt| ticks >= burnt) {
            let Some(half_gravity) = steer.fall else {
                self.reach(fired, Reached::End, hit(position.get(), flown, None));
                return true;
            };
            let from = fell_from.unwrap_or(here);
            let falling = ticks - burnt + 1;
            let point = fallen(from, velocity, half_gravity, falling);
            let Some(point) = point else {
                self.reach(fired, Reached::End, hit(position.get(), flown, None));
                return true;
            };
            (point, motion, heading, Some(from))
        } else if here.within_ground(goal, lock) {
            let speed = match (motion, steer.turn) {
                (SteeredMotion::Speed(speed), SteerTurnSpec::Rate(_)) => {
                    (speed + steer.acceleration).min(spec.speed)
                }
                (SteeredMotion::Velocity(velocity), SteerTurnSpec::Thrust(thrust)) => {
                    velocity.length().max(thrust.lock_speed)
                }
                (SteeredMotion::Speed(_), SteerTurnSpec::Thrust(_))
                | (SteeredMotion::Velocity(_), SteerTurnSpec::Rate(_)) => {
                    unreachable!("a steered flight moves as its steer turns")
                }
            };
            let point = here.step_toward(goal, speed);
            let motion = match motion {
                SteeredMotion::Speed(_) => SteeredMotion::Speed(speed),
                SteeredMotion::Velocity(_) => SteeredMotion::Velocity(point - here),
            };
            (point, motion, heading.turned(goal - here, None), None)
        } else {
            let aim = match steer.cruise {
                Some(cruise) if !here.within_ground(goal, cruise.dive) => {
                    ground.point(Vec3::new(goal.x, cruise.height, goal.z))
                }
                _ => goal,
            };
            let straight = flown < steer.straight;
            match (motion, steer.turn) {
                (SteeredMotion::Speed(speed), SteerTurnSpec::Rate(turn)) => {
                    let speed = (speed + steer.acceleration).min(spec.speed);
                    let heading = if straight {
                        heading
                    } else {
                        heading.turned(aim - here, turn)
                    };
                    let point = here + heading.get() * speed;
                    (point, SteeredMotion::Speed(speed), heading, None)
                }
                (SteeredMotion::Velocity(velocity), SteerTurnSpec::Thrust(thrust)) => {
                    let fall = Vec3::new(Num::ZERO, thrust.gravity, Num::ZERO);
                    let (thrusts, heading) = if straight {
                        (heading.get(), heading)
                    } else {
                        let way = thrust_way(aim - here, velocity - fall, steer.acceleration)
                            .unwrap_or_else(|| heading.get());
                        let thrusts = heading.turned(way, thrust.angle).get();
                        (thrusts, heading.turned(velocity, None))
                    };
                    let velocity =
                        velocity + thrusts * steer.acceleration - velocity * thrust.damping - fall;
                    (
                        here + velocity,
                        SteeredMotion::Velocity(velocity),
                        heading,
                        None,
                    )
                }
                (SteeredMotion::Speed(_), SteerTurnSpec::Thrust(_))
                | (SteeredMotion::Velocity(_), SteerTurnSpec::Rate(_)) => {
                    unreachable!("a steered flight moves as its steer turns")
                }
            }
        };
        // One that coasts is inert, so no deck ends it.
        let decked = (!coasts)
            .then(|| targets.decks().fallen_through(here, point))
            .flatten();
        let point = decked.unwrap_or(point);
        let moved = ground.position(point);
        let grounded = ground.metric() == Metric::Planar && moved.y < Num::ZERO;
        if !moved.within_bound() || grounded {
            let stands = if grounded {
                Vec3::new(moved.x, Num::ZERO, moved.z)
            } else {
                position.get()
            };
            self.reach(fired, Reached::End, hit(stands, flown, None));
            return true;
        }
        let step = point - here;
        let flown = flown + step.length();
        *position = Position::from(moved);
        *state = SteeredState {
            flown: Distance::new(flown).expect("a flight flies on"),
            steps: steps + 1,
            motion,
            heading,
            lost,
            fell_from,
        };
        if coasts {
            return false;
        }
        let sphere = Sphere {
            point,
            half: spec.half_width.into(),
            team,
            source: projectile.source(),
            aimed,
            hits: &spec.hits,
        };
        let direction = step.normalized();
        if let Some(met) = self.met(targets, sphere) {
            self.end_on(fired, targets, met, hit(moved, flown, direction));
            return true;
        }
        let arrived = tracked.is_none() && fell_from.is_none() && point == to;
        if decked.is_some() || arrived {
            self.reach(fired, Reached::End, hit(moved, flown, direction));
            return true;
        }
        false
    }

    /// Drops `aloft` a tick of its fall (04-capabilities/actions.md, A dropped bomb falls from
    /// rest): it stands below where it fell from by its drop over the ticks it fell, each tick's
    /// point computed from the start. Its sphere of half its width there meets the volumes of the
    /// living units its type's `hits` selects, and of the unit it aimed at, never its source's, the
    /// one of the lowest stable id its hit, where it ends; else it ends where its height over the
    /// deck or the ground under it falls below its end height, where its sphere meets the volume of
    /// a living unit its fall's `over` selects, or, on a planar map, on the ground, held there, as
    /// Zero Hour's bomb dies once below its `HeightDieUpdate`'s height, over the structures under
    /// it of `TargetHeightIncludesStructures` (04-capabilities/actions.md, A fall may end over the
    /// structures under it), and its physics holds it to the ground; on a deck it falls through, as
    /// a curve does; and where its drop leaves the world's bound or what a number holds.
    fn fall(
        &mut self,
        targets: &Targets<'_, '_>,
        aloft: Aloft<'_>,
        FallFlight { from, aimed, state }: FallFlight<'_>,
    ) -> bool {
        let Aloft {
            id,
            team,
            owner,
            spec,
            position,
            projectile,
            harmless,
        } = aloft;
        let fired = Fired {
            projectile,
            team,
            owner,
            harmless,
        };
        let fall = spec.fall().expect("a falling type has a fall");
        let ground = targets.ground();
        let hit = |position: Vec3| Hit {
            delivery: Some(id.into()),
            target: aimed.map(StableNumber::from),
            position,
            distance: from.y - position.y,
            direction: Some(Vec3::new(Num::ZERO, -Num::ONE, Num::ZERO)),
        };
        let steps = state.steps.checked_add(1);
        let height = steps
            .and_then(|steps| fall.drop(spec.speed, steps))
            .and_then(|drop| from.y.checked_sub(drop));
        let stands = height.map(|height| Vec3::new(from.x, height, from.z));
        let Some((steps, stands)) = steps.zip(stands.filter(|at| at.within_bound())) else {
            self.reach(fired, Reached::End, hit(position.get()));
            return true;
        };
        let grounded = ground.metric() == Metric::Planar && stands.y <= Num::ZERO;
        let stands = if grounded {
            Vec3::new(stands.x, Num::ZERO, stands.z)
        } else {
            stands
        };
        let [here, below] = [position.get(), stands].map(|at| ground.point(at));
        let decked = targets.decks().fallen_through(here, below);
        let stands = decked.map_or(stands, |at| ground.position(at));
        *position = Position::from(stands);
        state.steps = steps;
        let sphere = Sphere {
            point: ground.point(stands),
            half: spec.half_width.into(),
            team,
            source: projectile.source(),
            aimed,
            hits: &spec.hits,
        };
        let over = fall
            .over
            .is_some_and(|over| self.meets(targets, &sphere, over));
        if let Some(met) = self.met(targets, sphere) {
            self.end_on(fired, targets, met, hit(stands));
            return true;
        }
        let height = targets.decks().height_over(ground, stands);
        if grounded || decked.is_some() || height < fall.end_height || over {
            self.reach(fired, Reached::End, hit(stands));
            return true;
        }
        false
    }

    /// The unit of the lowest stable id whose volume `sphere` meets, touching included: a living
    /// unit its `hits` selects, or the unit it aimed at, never its source.
    fn met(&self, targets: &Targets<'_, '_>, sphere: Sphere<'_>) -> Option<StableId> {
        let Sphere {
            point,
            half,
            team,
            source,
            aimed,
            hits,
        } = sphere;
        let meets =
            |volume: Option<Volume>| volume.is_some_and(|volume| volume.reaches(point, half));
        let mut met = aimed.filter(|&aimed| aimed != source && meets(targets.volume_of(aimed)));
        if !hits.is_empty() {
            let grid = self.grid.expect("a curve finds the units near");
            grid.visit_near(point, half.get(), |body| {
                let Some(unit) = targets.target_at(body.key) else {
                    return ControlFlow::Continue(());
                };
                let selects = hits.selects(targets.relation(team, unit.team), unit.tags)
                    && !passes(self.offsets, body.key, unit.id, aimed);
                let lower = met.is_none_or(|met| unit.id < met);
                if selects && lower && unit.id != source && meets(targets.volume_at(body.key)) {
                    met = Some(unit.id);
                }
                ControlFlow::Continue(())
            });
        }
        met
    }

    /// Whether `sphere` meets the volume of a living unit `over` selects, by how the sphere's team
    /// regards the unit's, touching included, its source's among them.
    fn meets(&self, targets: &Targets<'_, '_>, sphere: &Sphere<'_>, over: Filter) -> bool {
        let grid = self.grid.expect("a fall finds the units near");
        let mut found = false;
        grid.visit_near(sphere.point, sphere.half.get(), |body| {
            found = targets.target_at(body.key).is_some_and(|unit| {
                over.selects(targets.relation(sphere.team, unit.team), unit.tags)
                    && targets
                        .volume_at(body.key)
                        .is_some_and(|volume| volume.reaches(sphere.point, sphere.half))
            });
            if found {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        });
        found
    }

    /// Ends `fired` on `struck`, the unit its flight met: its hit as `hit` says, and its end at
    /// the center of the unit's volume, so what measures from its end, as a splash, reaches the
    /// unit it struck whatever the height the unit flies at or the projectile's width
    /// (04-capabilities/combat.md, An attack may splash).
    fn end_on(&mut self, fired: Fired<'_>, targets: &Targets<'_, '_>, struck: StableId, hit: Hit) {
        self.reach(fired, Reached::Hit(struck), hit);
        let volume = targets.volume_of(struck);
        let center = volume.expect("a unit a flight met is a target").center();
        let end = Hit {
            position: targets.ground().position(center),
            ..hit
        };
        self.reach(fired, Reached::End, end);
    }

    /// What `fired` delivers as it reaches what `reach` says, as `hit` says: an attack's shot hit
    /// or end, with its damage and its roll, or its action's `on_hit` or `on_end`; nothing for one
    /// a decoy left harmless, as Zero Hour's `MissileAIUpdate::detonate` deals no damage once
    /// `m_noDamage` holds (04-capabilities/actions.md, A type may throw decoys).
    fn reach(&mut self, fired: Fired<'_>, reach: Reached, hit: Hit) {
        let Fired {
            projectile,
            team,
            owner,
            harmless,
        } = fired;
        if harmless {
            return;
        }
        let source = projectile.source();
        match projectile.payload() {
            Payload::Attack(damage) => self.deliveries.deliver(Delivered {
                payload: DeliveredPayload::Attack(AttackShot {
                    source,
                    allegiance: Allegiance { team, owner },
                    damage,
                }),
                reach,
                hit,
            }),
            Payload::Action {
                action,
                rank,
                start,
                launch,
                ..
            } => self.deliveries.deliver(Delivered {
                payload: DeliveredPayload::Action(Delivering {
                    source,
                    action,
                    rank,
                    start,
                    launch,
                }),
                reach,
                hit,
            }),
        }
    }
}

/// The point a fall from `from` at `velocity` a tick reaches after `ticks` ticks, by gravity of
/// twice `half_gravity` a tick squared, down: `from + velocity · t − half_gravity · t²`, each
/// product rounded once; none past what a number holds.
/// The way a thrust that reaches `to_goal` from a velocity of `velocity` pushes at `accel`, as
/// `calcDirectionToApplyThrust` solves its quadratic, whose least time `t` that is not negative
/// is always `|to_goal| / (|v| + a)`, so the way is `û (|v| + a) − v`; the way to the goal for a
/// speed of the acceleration, where the quadratic is none; none for a goal of no distance.
fn thrust_way(to_goal: Vec3, velocity: Vec3, accel: Num) -> Option<Vec3> {
    let toward = to_goal.normalized()?;
    let speed = velocity.length();
    if speed == accel {
        return Some(toward);
    }
    Some(
        (toward * (speed + accel) - velocity)
            .normalized()
            .unwrap_or(toward),
    )
}

fn fallen(from: Vec3, velocity: Vec3, half_gravity: Num, ticks: u64) -> Option<Vec3> {
    let ticks = i64::try_from(ticks).ok()?;
    let along = velocity.checked_mul(Num::from_int(ticks)?)?;
    let drop = half_gravity.checked_mul_int(ticks.checked_mul(ticks)?)?;
    let fallen = from.checked_add(along)?;
    Some(Vec3::new(fallen.x, fallen.y.checked_sub(drop)?, fallen.z))
}
