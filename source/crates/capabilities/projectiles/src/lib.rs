// A float's rounding and its NaNs differ by target and by a thread's flags, so the sim computes
// in none (07-determinism-core.md, One step: an `i128`, rounded once).
#![warn(clippy::float_arithmetic)]
#![expect(
    clippy::type_complexity,
    reason = "a Bevy query names its data and its filters in one type"
)]

use std::iter;
use std::num::NonZeroUsize;

use bevy_ecs::schedule::{IntoScheduleConfigs, SystemSet};
use bevy_ecs::world::World;
use campfire_actions::{
    ActionBook, ActionKind, ActionRange, ActionTarget, ActionsSystems, Aim, Delivery, DeliveryAims,
};
use campfire_common::EnumAll;
use campfire_declarations::{ById, Declarations, InstallCx, Module, ModuleSystems, SetPlace};
use campfire_deliveries::{Deliverers, Delivering, DeliverySystems, Launcher};
use campfire_geometry::Bounds;
use campfire_math::{Num, Vec3};
use campfire_sim::{Capability, Position, SimWorld, StableId};
use campfire_stats::StatsSystems;
use campfire_units::{Body, BodyUnit, MapBook, MatchGround, UnitGrid, UnitTypes};
use campfire_values::{EngineTag, TagProperties, UnitType};

use crate::decoy_spec::DecoySpec;
use crate::homers::Homers;
use crate::projectile::LaunchAim;

mod curve;
mod decoy_spec;
mod decoyed;
mod decoys;
mod decoys_data;
mod error;
mod flight_state;
mod flights;
mod flying;
mod free_fall_data;
mod heading;
mod homers;
mod launching;
mod projectile;
mod projectile_books;
mod projectile_data;
mod projectile_delivery_data;
mod projectile_flight;
mod projectile_launches;
mod projectile_spec;
mod projectiles_api;
mod projectiles_effect;
mod struck_units;

pub use crate::decoyed::Decoyed;
pub use crate::decoys::Decoys;
pub use crate::decoys_data::DecoysData;
pub use crate::error::{
    DecoysError, ProjectileDataError, ProjectileDeliveryError, ProjectileError, ProjectilesRefusal,
};
pub use crate::flight_state::{
    CurveState, FallState, FlightState, HomingState, LineState, SteeredMotion, SteeredState,
};
pub use crate::flying::Flying;
pub use crate::free_fall_data::{FallDrag, FreeFallData};
pub use crate::heading::Heading;
pub use crate::launching::Launching;
pub use crate::projectile::{Flight, Payload, Projectile};
pub use crate::projectile_launches::{Launch, LaunchPayload, ProjectileLaunches};

pub use crate::projectile_data::{
    CruiseData, CurveData, ProjectileData, ProjectileFlightData, ProjectileHits, SteerData,
    SteerDataBuilder, SteerTurn, StraightData, ThrustData,
};
pub use crate::projectile_delivery_data::ProjectileDeliveryData;
pub use crate::projectile_flight::ProjectileFlight;
pub use crate::projectile_spec::ProjectileSpec;
pub use crate::projectiles_api::ProjectilesApi;
pub use crate::struck_units::{Struck, StruckUnits};

/// The `projectiles` capability: projectile units, which ranged attacks fire and actions
/// deliver. It builds on stats, whose life tells a unit from a projectile and whose move speed cap
/// a homing projectile outruns; combat's attacks fire it when a match has both.
#[derive(Debug)]
pub struct Projectiles;

/// The steps of `projectiles`.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash, EnumAll)]
pub enum ProjectilesSystems {
    /// The volleys of decoys due are thrown, and the projectiles they drew turn, before the
    /// projectiles fly.
    Decoy,
    /// Projectiles fly a step, and their hits and ends run their actions' hooks.
    Fly,
    /// The ranged attacks and the actions that fire take their shots.
    TakeShots,
    /// The tick's shots launch.
    Launch,
    /// The launches of the tick's death actions, which run as units die, after the shots', take
    /// off before the dead units' modifiers end.
    LaunchDeaths,
}

impl ModuleSystems for ProjectilesSystems {
    const ALL: &'static [Self] = &Self::ALL;

    fn place(self) -> SetPlace {
        match self {
            Self::Decoy => SetPlace::at(ActionsSystems::Travel).before(Self::Fly),
            Self::Fly => SetPlace::at(ActionsSystems::Travel),
            Self::TakeShots => SetPlace::at(ActionsSystems::Fire),
            Self::Launch => SetPlace::at(ActionsSystems::Launch),
            Self::LaunchDeaths => {
                SetPlace::at(DeliverySystems::AfterDeaths).before(StatsSystems::ClearDead)
            }
        }
    }
}

impl Module for Projectiles {
    const CAPABILITY: Option<Capability> = Some(Capability::Projectiles);
    const NEEDS: &'static [Capability] = &[Capability::Stats];
    const USES: &'static [Capability] = &[];
    type Systems = ProjectilesSystems;

    fn declare<D: Declarations>(d: &mut D) {
        d.section::<ProjectileData>();
        d.engine_tags(&[Self::TAG]);
        d.component::<Projectile>();
        d.component::<FlightState>();
        d.cache::<Homers>();
        d.resource::<StruckUnits>();
        d.scratch::<ProjectileLaunches>();
        d.callback::<Deliverers>(Capability::Projectiles, Self::deliver);
        d.require::<Projectile, FlightState>();
        // A unit of a type of decoys holds them from its spawn, and each projectile holds whether
        // they drew it (04-capabilities/actions.md, A type may throw decoys).
        d.section::<DecoysData>();
        d.book::<ById<UnitType, DecoySpec>>(DecoySpec::book);
        d.component::<Decoys>();
        d.timed::<Decoys>();
        d.part::<BodyUnit, Decoys>(|at| at.of_type::<DecoySpec>().map(|_| Decoys::default()));
        d.component::<Decoyed>();
        d.timed::<Decoyed>();
        d.require::<Projectile, Decoyed>();
        d.observer(Flying::lose_teleported);
        d.observer(Flying::lose_died);
        d.extend::<UnitTypes>(|cx, types| {
            types.tag_section::<ProjectileData>(cx, Self::TAG.tag());
            Ok(())
        });
        d.listed::<ProjectileDeliveryData>();
        d.extend::<DeliveryAims>(Self::aims);
        d.book::<ById<UnitType, ProjectileSpec>>(ProjectileSpec::book);
        d.rule(Self::rule);
        d.rule(Self::deliveries_rule);
        d.api(ProjectilesApi::register);
    }

    /// Adds projectiles to a match. In Hit, before attacks strike, each projectile flies a step,
    /// and its hits and its end run their action's `on_hit` and `on_end`; after attacks strike
    /// and casts resolve, the tick's launches take off, and fly from the next tick. A teleport
    /// makes each projectile that homes on its unit lose it. In a match of a death action that
    /// delivers a projectile, the launches of the tick's deaths take off after them, and fly from
    /// the next tick too. A predicting client predicts no delivery, so it takes no shot,
    /// launches none and flies none.
    fn install(cx: &mut InstallCx<'_, Self::Systems>) {
        cx.server(ProjectilesSystems::TakeShots, Launching::take_shots);
        cx.server(ProjectilesSystems::Launch, Launching::launch);
        let deaths = cx.book::<ActionBook>().is_some_and(|book| {
            book.iter().any(|action| {
                action.kind == ActionKind::Death
                    && action
                        .delivery
                        .is_some_and(|delivery| delivery.capability == Capability::Projectiles)
            })
        });
        if deaths {
            cx.server(ProjectilesSystems::LaunchDeaths, Launching::launch_deaths);
        }
        let decoys = cx
            .book::<ById<UnitType, DecoySpec>>()
            .is_some_and(|decoys| !decoys.is_empty());
        if decoys {
            cx.server(
                ProjectilesSystems::Launch,
                Decoys::draw.before(Launching::launch),
            );
            cx.server(
                ProjectilesSystems::Decoy,
                (Decoys::throw, Decoyed::turn).chain(),
            );
        }
        cx.server(
            ProjectilesSystems::Fly,
            UnitGrid::before_reading(Flying::fly),
        );
    }
}

impl Projectiles {
    /// The engine tag of projectile types: a filter selects their units only when it names it.
    pub const TAG: EngineTag =
        EngineTag::new(6, "projectile", TagProperties::NONE.with_named_only());

    /// Launches the fan of `launcher`, which aimed at `target` from `from`: a homing projectile at
    /// a unit for a homing type; the fan's count of curve, steered or falling projectiles on one
    /// flight from its caster's center to its unit's center or to its point for a type that flies
    /// one, a falling one of no target to the ground under it; or the fan's projectiles along lines spread evenly over its
    /// spread around the aim, which for an action aimed at a point end there at the latest;
    /// nothing for another of no target, a unit that is gone, or an aim of no direction.
    fn deliver(world: &mut World, launcher: Launcher, from: Vec3, target: ActionTarget) {
        let Launcher {
            by,
            delivery: Delivery { unit_type, fan, .. },
        } = launcher;
        let book = world.resource::<ActionBook>();
        let action = book.get(by.action).expect("a cast's action is in the book");
        let to_point = matches!(action.aim, Aim::Point { .. });
        let spec = world
            .resource::<ById<UnitType, ProjectileSpec>>()
            .get(unit_type)
            .expect("a delivery's projectile type has a spec");
        if let (ActionTarget::Unit(unit), true) = (target, spec.homes()) {
            let homing = Flight::homing(unit);
            Self::push(world, by, unit_type, from, None, [homing]);
            return;
        }
        if matches!(
            spec.flight(),
            ProjectileFlight::Curve | ProjectileFlight::Steered | ProjectileFlight::Fall
        ) {
            let ground = world.resource::<MatchGround>();
            // A fall of no target, as a death's, falls to the ground under where it launches.
            let to = match target {
                ActionTarget::Unit(unit) => Self::center(world, unit),
                ActionTarget::Point(at) => Some(ground.point(at)),
                ActionTarget::None => (spec.flight() == ProjectileFlight::Fall)
                    .then(|| ground.point(Vec3::new(from.x, Num::ZERO, from.z))),
            };
            let Some(to) = to else {
                return;
            };
            let body = world
                .entity_of(by.source)
                .and_then(|source| world.get::<Body>(source));
            let aim = LaunchAim {
                from: Body::center(body, from, ground),
                to,
                way: None,
                aimed: target.unit(),
            };
            let launch = ground.position(aim.from);
            let flight = Flight::aimed(aim, spec, ground);
            let flights = iter::repeat_n(flight, NonZeroUsize::from(fan.count).get());
            Self::push(world, by, unit_type, launch, None, flights);
            return;
        }
        let Some(at) = target.position(world) else {
            return;
        };
        let offset = world.resource::<MapBook>().metric().offset(from, at);
        let Some(aim) = offset.normalized() else {
            return;
        };
        let range = Self::range(spec, action.values(by.rank).range);
        let distance = offset.length();
        let range = if to_point {
            Some(range.map_or(distance, |range| range.min(distance)))
        } else {
            range
        };
        let bounds = world.resource::<MapBook>().bounds;
        let flights = (0..fan.count.get()).map(|at| {
            let direction = aim.rotated_y(fan.turn(at).sin_cos());
            let reach = Self::reach(bounds, range, from, direction);
            Flight::line(from, direction, reach, target.unit())
        });
        Self::push(world, by, unit_type, from, None, flights);
    }

    /// The center of the unit `id` in `world`, as `Body::center` gives it; none for a unit that is
    /// gone.
    fn center(world: &World, id: StableId) -> Option<Vec3> {
        let entity = world.entity_of(id)?;
        let position = world.get::<Position>(entity)?.get();
        let body = world.get::<Body>(entity);
        Some(Body::center(
            body,
            position,
            world.resource::<MatchGround>(),
        ))
    }

    /// The range of a line projectile of `spec`: its type's, or else `range`, its action's at
    /// its rank; `None` for a global range.
    const fn range(spec: &ProjectileSpec, range: ActionRange) -> Option<Num> {
        match (spec.own_range(), range) {
            (Some(meters), _) => Some(meters),
            (None, ActionRange::Meters(meters)) => Some(meters.get()),
            (None, ActionRange::Global) => None,
        }
    }

    /// The range of a line projectile of `unit_type` of `by`, as `range` gives it.
    fn line_range(world: &World, by: Delivering, unit_type: UnitType) -> Option<Num> {
        let action = world
            .resource::<ActionBook>()
            .get(by.action)
            .expect("a delivery's action is in the book");
        let spec = world
            .resource::<ById<UnitType, ProjectileSpec>>()
            .get(unit_type)
            .expect("a delivery's projectile type has a spec");
        Self::range(spec, action.values(by.rank).range)
    }

    /// How far a line of `range` flies from `from` along `direction`: up to the edge of the map's
    /// bounds, which a global range flies to.
    fn reach(bounds: Bounds, range: Option<Num>, from: Vec3, direction: Vec3) -> Num {
        let exit = bounds.exit(from, direction);
        range.map_or(exit, |range| range.min(exit))
    }

    /// Queues `flights` of `unit_type` from `from` as one cast of `by`; with `id`, one flight,
    /// which a script launched with the id it took.
    fn push(
        world: &mut World,
        by: Delivering,
        unit_type: UnitType,
        from: Vec3,
        id: Option<StableId>,
        flights: impl IntoIterator<Item = Flight>,
    ) {
        let mut launches = world.resource_mut::<ProjectileLaunches>();
        let cast = launches.cast();
        let before = launches.len();
        launches.extend(flights.into_iter().map(|flight| Launch {
            id,
            from,
            unit_type,
            flight,
            payload: LaunchPayload::Action { by, cast },
            decoyed: None,
        }));
        debug_assert!(
            id.is_none() || launches.len() == before + 1,
            "a script's id is one flight's"
        );
    }
}

#[cfg(feature = "internals")]
pub mod internals {
    use bevy_ecs::world::World;
    use campfire_actions::{LaunchId, ShotDamage};
    use campfire_declarations::ById;
    use campfire_declarations::internals::BookLoad;
    use campfire_deliveries::Delivering;
    use campfire_math::{Num, Vec3};
    use campfire_sim::{EntityIndex, MatchRate, Position, StableId};
    use campfire_units::{MapBook, MatchGround, UnitTypeBook, Units};
    use campfire_values::{ActionId, DamageKind, Rank, UnitType};

    use crate::Projectiles;
    use crate::decoy_spec::DecoySpec;
    use crate::decoys_data::DecoysData;
    use crate::projectile::{Flight, LaunchAim, Payload, Projectile};
    use crate::projectile_data::ProjectileData;
    use crate::projectile_launches::{Launch, LaunchPayload, ProjectileLaunches};
    use crate::projectile_spec::ProjectileSpec;

    impl Projectiles {
        /// Makes `unit_type` a projectile type of `data`, tagged `projectile`, its speed a tick at
        /// the match's rate: its `hits` filter names tags of the match's.
        pub fn load_type(world: &mut World, unit_type: UnitType, data: &ProjectileData) {
            let rate = *world.resource::<MatchRate>();
            Units::change_types(world, |_, types| types.give_tag(unit_type, Self::TAG.tag()));
            let tags = world.resource::<UnitTypeBook>().tags();
            let spec = ProjectileSpec::of(data, tags, rate)
                .expect("a test's projectile hits tags its match has");
            ById::<UnitType, ProjectileSpec>::amend(world, |_, book| book.set(unit_type, spec));
        }

        /// Gives `unit_type` the decoys of `data`, of the decoy type `decoy`, its filters naming
        /// tags of the match's, its times in ticks of the match's rate.
        pub fn give_decoys(
            world: &mut World,
            unit_type: UnitType,
            decoy: UnitType,
            data: &DecoysData,
        ) {
            let rate = *world.resource::<MatchRate>();
            let tags = world.resource::<UnitTypeBook>().tags();
            let spec = DecoySpec::of(data, decoy, tags, rate)
                .expect("a test's decoys name tags its match has");
            Units::give_type(world, unit_type, spec);
        }

        /// Launches a projectile of the line type `unit_type` from `source` at the origin along the
        /// unit vector `direction`, up to the map's bounds as a cast flies, carrying 10 damage,
        /// from the next tick.
        pub fn fire_line(
            world: &mut World,
            source: StableId,
            unit_type: UnitType,
            direction: Vec3,
        ) {
            let range = world
                .resource::<ById<UnitType, ProjectileSpec>>()
                .get(unit_type)
                .unwrap()
                .own_range();
            let bounds = world.resource::<MapBook>().bounds;
            let reach = Self::reach(bounds, range, Vec3::ZERO, direction);
            world.resource_mut::<ProjectileLaunches>().push(Launch {
                id: None,
                from: Vec3::ZERO,
                unit_type,
                flight: Flight::line(Vec3::ZERO, direction, reach, None),
                payload: LaunchPayload::Attack {
                    source,
                    damage: Self::ten(),
                },
                decoyed: None,
            });
        }

        /// Launches a projectile of the type `unit_type`, which flies at an aim, from `source` at
        /// `from`, a point in space, at the unit `target`'s center, carrying 10 damage, from the
        /// next tick; none for a target that is gone.
        pub fn fire_aimed(
            world: &mut World,
            source: StableId,
            unit_type: UnitType,
            from: Vec3,
            target: StableId,
        ) {
            let Some(to) = Self::center(world, target) else {
                return;
            };
            let spec = world
                .resource::<ById<UnitType, ProjectileSpec>>()
                .get(unit_type)
                .unwrap();
            let ground = world.resource::<MatchGround>();
            let aim = LaunchAim {
                from,
                to,
                way: None,
                aimed: Some(target),
            };
            let flight = Flight::aimed(aim, spec, ground);
            let launch = ground.position(from);
            world.resource_mut::<ProjectileLaunches>().push(Launch {
                id: None,
                from: launch,
                unit_type,
                flight,
                payload: LaunchPayload::Attack {
                    source,
                    damage: Self::ten(),
                },
                decoyed: None,
            });
        }

        /// Launches a projectile of the line type `unit_type` that `by` delivers, from the origin
        /// along the unit vector `direction`, up to the map's bounds, from the next tick.
        pub fn deliver_line(
            world: &mut World,
            by: Delivering,
            unit_type: UnitType,
            direction: Vec3,
        ) {
            let range = world
                .resource::<ById<UnitType, ProjectileSpec>>()
                .get(unit_type)
                .unwrap()
                .own_range();
            let bounds = world.resource::<MapBook>().bounds;
            let reach = Self::reach(bounds, range, Vec3::ZERO, direction);
            let flight = Flight::line(Vec3::ZERO, direction, reach, None);
            Self::push(world, by, unit_type, Vec3::ZERO, None, [flight]);
        }

        /// The launch each projectile of an action carries, by stable id.
        pub fn carried_launches(world: &World) -> Vec<Option<LaunchId>> {
            let projectiles = world.resource::<EntityIndex>().iter();
            projectiles
                .filter_map(|(_, entity)| world.get::<Projectile>(entity))
                .map(|projectile| match projectile.payload() {
                    Payload::Action { launch, .. } => launch,
                    Payload::Attack(_) => panic!("an action's projectile"),
                })
                .collect()
        }

        /// A test shot's damage: 10 of the first kind, of the first rank of action 0, of no roll.
        const fn ten() -> ShotDamage {
            ShotDamage {
                action: ActionId::new(0),
                rank: Rank::FIRST,
                amount: Num::int(10),
                outer: None,
                kind: DamageKind::new(0),
                roll: Num::ZERO,
            }
        }

        /// The roll each projectile carries, by stable id.
        pub fn rolls(world: &World) -> Vec<Num> {
            let projectiles = world.resource::<EntityIndex>().iter();
            projectiles
                .filter_map(|(_, entity)| world.get::<Projectile>(entity))
                .map(|projectile| match projectile.payload() {
                    Payload::Attack(damage) => damage.roll,
                    Payload::Action { .. } => panic!("an attack's projectile"),
                })
                .collect()
        }

        /// Where each projectile is, by stable id.
        pub fn projectiles(world: &World) -> Vec<Vec3> {
            world
                .resource::<EntityIndex>()
                .iter()
                .filter(|&(_, entity)| world.get::<Projectile>(entity).is_some())
                .map(|(_, entity)| world.get::<Position>(entity).unwrap().get())
                .collect()
        }
    }
}
