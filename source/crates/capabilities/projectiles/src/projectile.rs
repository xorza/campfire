use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::world::{DeferredWorld, World};
use campfire_actions::{ActionBook, EffectListBook, LaunchId, ShotDamage};
use campfire_declarations::ById;
use campfire_math::{Num, Vec3};
use campfire_names::MatchNames;
use campfire_sim::{SimComponent, StableId};
use campfire_states::{Replication, SentOnce};
use campfire_units::{DeliveryEntity, MatchGround};
use campfire_values::{ActionId, ActionStart, Rank, UnitType};
use campfire_visibility::DataKind;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::curve::{Curve, MAX_POINTS};
use crate::heading::Heading;
use crate::homers::Homers;
use crate::projectile_flight::ProjectileFlight;
use crate::projectile_spec::ProjectileSpec;

/// A projectile unit in flight: whose it is, how it flies, at its type's speed, and what it
/// carries. None of it changes as it flies; its `FlightState` does.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize)]
#[component(immutable, on_insert = Self::inserted, on_discard = Self::discarded)]
#[require(DeliveryEntity)]
pub struct Projectile {
    source: StableId,
    flight: Flight,
    payload: Payload,
}

/// How a projectile flies: homing on a unit; along a line from `from`, where it launched, a
/// unit vector on the ground or in space, for `range` meters, with the unit its action aimed at,
/// if one; on a curve from `from` to `to`, points in space, in `points` points, with the unit
/// it aimed at, if one, which its end follows; steered from its first `heading`, with the unit
/// it aimed at, if one, toward that unit when it `tracks` it, else to `to`, a point in space; or
/// falling from `from`, the position it launched at, aimed at the unit `aimed`, if one, else at
/// `to`, a point in space, which its fall does not follow. Each step of a line ends
/// at its place along the line from `from`, and each point of a curve is the curve's value,
/// rounded once, so no rounding gathers over its steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Flight {
    Homing {
        target: StableId,
    },
    Line {
        from: Vec3,
        direction: Vec3,
        range: Num,
        aimed: Option<StableId>,
    },
    Curve {
        from: Vec3,
        to: Vec3,
        aimed: Option<StableId>,
        points: u32,
    },
    Steered {
        aimed: Option<StableId>,
        tracks: bool,
        to: Vec3,
        heading: Heading,
    },
    Fall {
        from: Vec3,
        to: Vec3,
        aimed: Option<StableId>,
    },
}

/// Where a curve or a steered projectile launches: from its weapon's barrel or its source's
/// center to its target's center or its point, points in space, the way its barrel leaves along,
/// a unit, if it has one, and the unit it aims at, if one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LaunchAim {
    pub(crate) from: Vec3,
    pub(crate) to: Vec3,
    pub(crate) way: Option<Vec3>,
    pub(crate) aimed: Option<StableId>,
}

impl Flight {
    pub(crate) const fn homing(target: StableId) -> Self {
        Self::Homing { target }
    }

    /// The curve of `spec`, whose type flies one, as `aim` launches it over the match's `ground`:
    /// its count of points at the type's speed, ⌈length ÷ speed⌉.
    fn curve(aim: LaunchAim, spec: &ProjectileSpec, ground: &MatchGround) -> Self {
        let LaunchAim {
            from, to, aimed, ..
        } = aim;
        let shape = spec.curve().expect("a curve's type has a curve");
        let curve = Curve::new(from, to, &shape, ground.highest_along(from, to));
        Self::Curve {
            from,
            to,
            aimed,
            points: curve.count(spec.speed),
        }
    }

    /// The flight `aim` launches of a type of `spec` that flies at an aim, over the match's
    /// `ground`: steered toward the unit it aims at, when its type tracks one, or to its point,
    /// leaving along its barrel's way, or toward its target with none (04-capabilities/actions.md,
    /// A steered flight leaves along its barrel); falling from where it launches; or on its curve.
    pub(crate) fn aimed(aim: LaunchAim, spec: &ProjectileSpec, ground: &MatchGround) -> Self {
        if spec.fall().is_some() {
            return Self::Fall {
                from: ground.position(aim.from),
                to: aim.to,
                aimed: aim.aimed,
            };
        }
        let Some(steer) = spec.steer() else {
            return Self::curve(aim, spec, ground);
        };
        let LaunchAim {
            from,
            to,
            way,
            aimed,
        } = aim;
        let heading = way.map_or_else(
            || Heading::toward(from, to),
            |way| Heading::launched(way, from, to),
        );
        Self::Steered {
            aimed,
            tracks: steer.tracks && aimed.is_some(),
            to,
            heading,
        }
    }

    /// The unit it homes on, or is steered tracking.
    pub(crate) const fn tracked(self) -> Option<StableId> {
        match self {
            Self::Homing { target }
            | Self::Steered {
                aimed: Some(target),
                tracks: true,
                ..
            } => Some(target),
            Self::Steered { .. } | Self::Line { .. } | Self::Curve { .. } | Self::Fall { .. } => {
                None
            }
        }
    }

    /// How it flies, as its type does.
    pub(crate) const fn kind(self) -> ProjectileFlight {
        match self {
            Self::Homing { .. } => ProjectileFlight::Homing,
            Self::Line { .. } => ProjectileFlight::Line,
            Self::Curve { .. } => ProjectileFlight::Curve,
            Self::Steered { .. } => ProjectileFlight::Steered,
            Self::Fall { .. } => ProjectileFlight::Fall,
        }
    }

    /// A flight from `from` along `direction` for `range`, aimed at `aimed` if a unit.
    pub(crate) const fn line(
        from: Vec3,
        direction: Vec3,
        range: Num,
        aimed: Option<StableId>,
    ) -> Self {
        Self::Line {
            from,
            direction,
            range,
            aimed,
        }
    }
}

/// What a projectile carries: an attack's damage of `kind`, the rank of its weapon's slot and the
/// roll it drew, or the action at `rank` whose `on_hit` and `on_end` it runs, or its `launch`'s
/// lists when a listed launch set it out, with the projectiles of its cast in `group`, named by
/// the first of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Payload {
    Attack(ShotDamage),
    Action {
        action: ActionId,
        rank: Rank,
        start: Option<ActionStart>,
        launch: Option<LaunchId>,
        group: StableId,
    },
}

impl Projectile {
    /// `None` unless a line's range is not negative, a curve has from 1 to `MAX_POINTS` points,
    /// an attack's amount is not negative, and its roll is at least 0 and less than 1.
    pub fn new(source: StableId, flight: Flight, payload: Payload) -> Option<Self> {
        let flies = match flight {
            Flight::Homing { .. } | Flight::Steered { .. } | Flight::Fall { .. } => true,
            Flight::Line { range, .. } => range >= Num::ZERO,
            Flight::Curve { points, .. } => (1..=MAX_POINTS).contains(&points),
        };
        let carries = match payload {
            Payload::Attack(ShotDamage { amount, roll, .. }) => {
                amount >= Num::ZERO && Num::ZERO <= roll && roll < Num::ONE
            }
            Payload::Action { .. } => true,
        };
        (flies && carries).then_some(Self {
            source,
            flight,
            payload,
        })
    }

    pub const fn source(&self) -> StableId {
        self.source
    }

    pub const fn flight(&self) -> Flight {
        self.flight
    }

    pub(crate) const fn payload(&self) -> Payload {
        self.payload
    }

    /// The action whose shot it is, of an attack's damage or of an action it carries.
    pub const fn action(&self) -> ActionId {
        match self.payload {
            Payload::Attack(damage) => damage.action,
            Payload::Action { action, .. } => action,
        }
    }

    /// Adds the projectile of `context` to the homers when it homes on a unit, in a match of
    /// projectiles.
    fn inserted(mut world: DeferredWorld<'_>, context: HookContext) {
        let entity = context.entity;
        let target = world.get::<Self>(entity).and_then(Self::homed);
        if let (Some(target), Some(mut homers)) = (target, world.get_resource_mut::<Homers>()) {
            homers.add(target, entity);
        }
    }

    /// Takes the projectile of `context` out of the homers, as its part is replaced or goes,
    /// which Bevy calls a discard.
    fn discarded(mut world: DeferredWorld<'_>, context: HookContext) {
        let entity = context.entity;
        let target = world.get::<Self>(entity).and_then(Self::homed);
        if let (Some(target), Some(mut homers)) = (target, world.get_resource_mut::<Homers>()) {
            homers.remove(target, entity);
        }
    }

    /// The unit it homes on, or is steered tracking.
    pub(crate) const fn homed(&self) -> Option<StableId> {
        self.flight.tracked()
    }

    /// It, its flight turned to track `decoy` in place of its target, as a decoy draws it
    /// (04-capabilities/actions.md, A type may throw decoys).
    pub(crate) const fn toward(&self, decoy: StableId) -> Self {
        let flight = match self.flight {
            Flight::Homing { .. } => Flight::Homing { target: decoy },
            Flight::Steered {
                tracks: true,
                to,
                heading,
                ..
            } => Flight::Steered {
                aimed: Some(decoy),
                tracks: true,
                to,
                heading,
            },
            Flight::Steered { .. }
            | Flight::Line { .. }
            | Flight::Curve { .. }
            | Flight::Fall { .. } => {
                panic!("only a projectile that tracks a unit turns to a decoy")
            }
        };
        Self { flight, ..*self }
    }
}

impl SimComponent for Projectile {
    const NAME: &'static str = "projectiles.projectile";
    type Host = DeliveryEntity;

    // A projectile of a type with no flight or another flight, of an action the book lacks or at
    // a rank past its ranks, of a launch past the book's, or of a damage kind the mode lacks, has
    // no rules for its flight or its hit; its action's start lies within the world's bound, as every place does.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let specs = world.resource::<ById<UnitType, ProjectileSpec>>();
        let flies = world
            .get::<UnitType>(entity)
            .and_then(|&unit_type| specs.get(unit_type))
            .is_some_and(|spec| spec.flight() == self.flight.kind());
        let book = world.resource::<ActionBook>();
        // A line's origin and a curve's and a fall's ends lie within the world's bound, as every
        // place does.
        let within = |at: Vec3| at.within_bound();
        let origin = match self.flight {
            Flight::Line { from, .. } => within(from),
            Flight::Curve { from, to, .. } | Flight::Fall { from, to, .. } => {
                within(from) && within(to)
            }
            Flight::Steered { to, .. } => within(to),
            Flight::Homing { .. } => true,
        };
        let carries = match self.payload {
            Payload::Attack(ShotDamage {
                action, rank, kind, ..
            }) => {
                book.is_ranked(action, rank) && world.resource::<MatchNames>().has_damage_kind(kind)
            }
            Payload::Action {
                action,
                rank,
                start,
                launch,
                ..
            } => {
                let launched = launch.is_none_or(|launch| {
                    world
                        .get_resource::<EffectListBook>()
                        .is_some_and(|lists| lists.has_launch(launch))
                });
                book.is_ranked(action, rank) && launched && start.is_none_or(ActionStart::check)
            }
        };
        flies && origin && carries
    }
}

impl Replication for Projectile {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnce;
}

/// A snapshot is untrusted, so a projectile that `new` refuses fails to decode.
impl<'de> Deserialize<'de> for Projectile {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        struct Fields {
            source: StableId,
            flight: Flight,
            payload: Payload,
        }
        let Fields {
            source,
            flight,
            payload,
        } = Fields::deserialize(deserializer)?;
        Self::new(source, flight, payload)
            .ok_or_else(|| D::Error::custom("projectile out of its limits"))
    }
}
