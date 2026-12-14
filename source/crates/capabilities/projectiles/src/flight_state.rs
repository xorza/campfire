use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_declarations::ById;
use campfire_math::{Distance, Num, Vec3};
use campfire_sim::SimComponent;
use campfire_states::{NotSent, Replication};
use campfire_units::DeliveryEntity;
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::heading::Heading;
use crate::projectile::{Flight, Projectile};
use crate::projectile_spec::ProjectileSpec;

/// What changes of a projectile in flight, one case for each case of its `Flight`
/// (04-capabilities/actions.md, One state case for each flight). No client reads it. A snapshot is
/// untrusted, and each case's meters are a `Distance`, so a flight of fewer than 0 meters fails
/// to decode.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlightState {
    Homing(HomingState),
    Line(LineState),
    Curve(CurveState),
    Steered(SteeredState),
    Fall(FallState),
}

/// A homing flight's state: the meters it flew, and whether a teleport or the death of the unit
/// it homes on lost it, which ends it in its next step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HomingState {
    pub flown: Distance,
    pub lost: bool,
}

/// A line's state: the meters of its range it flew.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineState {
    pub flown: Distance,
}

/// A curve's state: the meters it flew, the points it stood at, and its last control point,
/// which follows the unit it aimed at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CurveState {
    pub flown: Distance,
    pub steps: u32,
    pub end: Vec3,
}

/// A steered flight's state: the meters it flew, the ticks it flew, its speed a tick, its
/// heading, whether it lost the unit it tracks, and the point in space it started to fall at,
/// once its fuel ran out, from which its fall is computed (04-capabilities/actions.md, A falling
/// projectile is a closed form).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SteeredState {
    pub flown: Distance,
    pub steps: u32,
    pub speed: Num,
    pub heading: Heading,
    pub lost: bool,
    pub fell_from: Option<Vec3>,
}

/// A fall's state: the ticks it fell, from which its drop is computed
/// (04-capabilities/actions.md, A dropped bomb falls from rest).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FallState {
    pub steps: u32,
}

impl FlightState {
    /// The state of `flight`, of a type of `spec`, as it launches, none of it flown: a curve at
    /// none of its points, its end where it aimed; a steered flight at its type's launch speed
    /// along its first heading; a fall at rest.
    pub(crate) fn of(flight: Flight, spec: &ProjectileSpec) -> Self {
        match flight {
            Flight::Fall { .. } => Self::Fall(FallState::default()),
            Flight::Homing { .. } => Self::Homing(HomingState::default()),
            Flight::Line { .. } => Self::Line(LineState::default()),
            Flight::Curve { to, .. } => Self::Curve(CurveState {
                flown: Distance::ZERO,
                steps: 0,
                end: to,
            }),
            Flight::Steered { heading, .. } => Self::Steered(SteeredState {
                flown: Distance::ZERO,
                steps: 0,
                speed: spec.steer().expect("a steered type has a steer").launch,
                heading,
                lost: false,
                fell_from: None,
            }),
        }
    }

    /// Loses the unit a homing flight homes on or a steered one tracks; nothing for a line, a
    /// curve or a fall, which hold none.
    pub(crate) const fn lose_target(&mut self) {
        match self {
            Self::Homing(HomingState { lost, .. }) | Self::Steered(SteeredState { lost, .. }) => {
                *lost = true;
            }
            Self::Line(_) | Self::Curve(_) | Self::Fall(_) => {}
        }
    }
}

impl SimComponent for FlightState {
    const NAME: &'static str = "projectiles.flight_state";
    type Host = DeliveryEntity;

    // Its projectile's kind: a line's flown within its range, a curve's at most at its last
    // point, its end within the world's bound, and a steered one's of a speed from 0 to its
    // type's, lost only when it tracks a unit, and falling only by a steer that falls, from a
    // point within the world's bound.
    fn check(&self, world: &World, entity: Entity) -> bool {
        world.get::<Projectile>(entity).is_some_and(|projectile| {
            match (projectile.flight(), *self) {
                (Flight::Homing { .. }, Self::Homing(_)) => true,
                (Flight::Line { range, .. }, Self::Line(line)) => line.flown.get() <= range,
                (Flight::Curve { points, .. }, Self::Curve(curve)) => {
                    curve.steps <= points && curve.end.within_bound()
                }
                (Flight::Steered { aimed, tracks, .. }, Self::Steered(steered)) => {
                    let spec = world.get::<UnitType>(entity).and_then(|&unit_type| {
                        world
                            .resource::<ById<UnitType, ProjectileSpec>>()
                            .get(unit_type)
                    });
                    let falls = spec
                        .and_then(ProjectileSpec::steer)
                        .is_some_and(|steer| steer.fall.is_some());
                    spec.is_some_and(|spec| (Num::ZERO..=spec.speed).contains(&steered.speed))
                        && (tracks || !steered.lost)
                        && (!tracks || aimed.is_some())
                        && steered
                            .fell_from
                            .is_none_or(|from| falls && from.within_bound())
                }
                (Flight::Fall { .. }, Self::Fall(_)) => true,
                (
                    Flight::Homing { .. }
                    | Flight::Line { .. }
                    | Flight::Curve { .. }
                    | Flight::Steered { .. }
                    | Flight::Fall { .. },
                    _,
                ) => false,
            }
        })
    }
}

impl Replication for FlightState {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
