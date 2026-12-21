use bevy_ecs::bundle::{Bundle, NoBundleEffect};
use bevy_ecs::entity::Entity;
use bevy_ecs::query::Without;
use bevy_ecs::world::World;
use campfire_common::{PlayerSlot, Ticks};
use campfire_declarations::Scratch;
use campfire_math::{Distance, Num, Vec3};
use campfire_script::{Effect, EffectKind, Frame};
use campfire_sim::{Position, SimWorld, StableId};
use campfire_units::{
    Cargo, Cargoes, Dead, Facing, Lifespan, OpenCellRun, SpawnAt, Spawner, Stuck, Tethered,
    TimedDeath, TrackLevel, TrackLevels, UnitsWorld, Walk,
};
use campfire_values::{TrackId, UnitType};

use crate::player_bars::{BarChange, PlayerBars, TypeBar};
use crate::spawn_level::SpawnLevel;
use crate::tethered_end::TetheredEnd;

/// A change of the match's units a listed effect queued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActionsEffect {
    /// A unit a listed `spawn` makes, `at` its place, of the acting unit's team and player, with
    /// a timed life of `life` when it has one, stuck to the unit `stuck` and tethered to the unit
    /// `tethered` when it is, at its maker's level on a track when it `inherits` it, and at the
    /// open cell nearest its place within `open` of it when it walks and one is, facing as the unit
    /// `faces` does, a dead one too, when it is given and has a facing.
    Spawn {
        at: SpawnAt,
        life: Option<SpawnEnd>,
        stuck: Option<Stuck>,
        tethered: Option<Tethered>,
        inherits: Option<Inherits>,
        open: Option<Distance>,
        faces: Option<StableId>,
    },
    /// A unit a listed `spawn` makes inside a new container, `at` its place: the container spawns
    /// there as `container` says, the unit inside it as its rider, and walks to `to` when it is
    /// given (04-capabilities/interaction.md, A parachute is a flying container).
    SpawnInside {
        at: SpawnAt,
        container: SpawnAt,
        to: Option<Vec3>,
    },
    /// `unit` leaves the match as the tick ends, with no death, unless it is dead or its life
    /// ends sooner (04-capabilities/actions.md, A remove leaves no body).
    Remove { unit: StableId },
    /// `unit` leaves the match as a removal does, and a unit of `unit_type` of the id `id` spawns
    /// whole in its place, at its facing, of its team and its owner, unless it is dead
    /// (04-capabilities/actions.md, A replace is an effect).
    Replace {
        unit: StableId,
        id: StableId,
        unit_type: UnitType,
    },
    /// Each living unit of `unit_type` tethered to `maker` ends as `end` says: it dies in this
    /// tick's Resolve stage, or the next's once that ran, or leaves as the tick ends, with no
    /// death, unless its end comes sooner (04-capabilities/actions.md, A remote charge waits for
    /// its maker).
    EndTethered {
        maker: StableId,
        unit_type: UnitType,
        end: TetheredEnd,
    },
    /// `bar` barred from `player`, or allowed again, as `change` says (04-capabilities/actions.md,
    /// A player may be barred from an action).
    Bar {
        player: PlayerSlot,
        bar: TypeBar,
        change: BarChange,
    },
}

/// The track a spawn takes its maker's level on, and that maker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Inherits {
    pub(crate) track: TrackId,
    pub(crate) maker: StableId,
}

impl Inherits {
    /// The level its spawn starts at: its maker's on its track, when the maker stands and stands
    /// above the first level, which every unit starts at, or none.
    fn level(self, world: &World) -> Option<SpawnLevel> {
        let maker = world.entity_of(self.maker)?;
        let level = world.get::<TrackLevels>(maker)?.level(self.track);
        (level.get() > 1).then_some(SpawnLevel(TrackLevel {
            track: self.track,
            level,
        }))
    }
}

/// How a spawn's timed life ends, after its ticks: it leaves with no death, or it dies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpawnEnd {
    Leaves(Ticks),
    Dies(Ticks),
}

impl Effect for ActionsEffect {
    const KIND: EffectKind = EffectKind::Change;

    // A spawn's unit spawns with the id the call took, and its lifespan of `life` ticks from this
    // one, or its timed death, and its ties with it, so it spawns whole. A removal is a life that
    // ends with this tick, so the unit leaves as the timed lives do, after every system of the tick
    // read it; a kill of the tethered is a timed death of this tick, so their deaths come after the
    // tick's damage, as the deaths' record holds them, and their removal a life that ends with it.
    fn apply(self, world: &mut World, frame: &mut Frame) {
        let now = frame.running().now;
        match self {
            Self::Spawn {
                mut at,
                life,
                stuck,
                tethered,
                inherits,
                open,
                faces,
            } => {
                let facing = faces
                    .and_then(|unit| world.entity_of(unit))
                    .and_then(|entity| world.get::<Facing>(entity));
                if let Some(facing) = facing {
                    at.angle = facing.degrees();
                }
                if let Some(within) = open {
                    at.position =
                        OpenCellRun::kept_within(world, at.unit_type, at.position, within);
                }
                let level = inherits.and_then(|inherits| inherits.level(world));
                let ties = Ties {
                    stuck,
                    tethered,
                    level,
                };
                match life {
                    None => ties.spawn(world, at, ()),
                    Some(SpawnEnd::Leaves(life)) => {
                        ties.spawn(world, at, Lifespan::until(now.after(life)));
                    }
                    Some(SpawnEnd::Dies(life)) => {
                        ties.spawn(world, at, TimedDeath::at(now.after(life)));
                    }
                }
            }
            Self::SpawnInside { at, container, to } => {
                world.resource_mut::<Cargoes>().push(Cargo {
                    container: container.id,
                    rider: at.id,
                    unit_type: at.unit_type,
                });
                let entity = Spawner::spawn(world, container, ());
                debug_assert!(
                    world.resource::<Cargoes>().is_clear(),
                    "a container takes its rider as it spawns"
                );
                if let Some(to) = to {
                    Walk::go_to(world, entity, Some(to));
                }
            }
            Self::Remove { unit } => {
                if let Some(entity) = world.entity_of(unit) {
                    world.end_life(entity, now);
                }
            }
            Self::Replace {
                unit,
                id,
                unit_type,
            } => {
                let living = world
                    .entity_of(unit)
                    .filter(|&entity| world.get::<Dead>(entity).is_none());
                let Some(entity) = living else {
                    return;
                };
                let side = world.allegiance_of(unit).expect("a unit stands on a team");
                let position = world
                    .get::<Position>(entity)
                    .expect("a unit stands at a place");
                let angle = world
                    .get::<Facing>(entity)
                    .map_or(Num::ZERO, |facing| facing.degrees());
                let at = SpawnAt {
                    id,
                    unit_type,
                    side,
                    position: position.get(),
                    angle,
                    variation: None,
                };
                world.end_life(entity, now);
                Spawner::spawn(world, at, ());
            }
            Self::EndTethered {
                maker,
                unit_type,
                end,
            } => {
                let mut units = world.query_filtered::<TetheredUnit<'_>, Without<Dead>>();
                let ending: Vec<Entity> = units
                    .iter(world)
                    .filter(|&(_, tethered, &of, death)| {
                        tethered.maker() == maker
                            && of == unit_type
                            && death.is_none_or(|death| death.tick() > now)
                    })
                    .map(|(entity, ..)| entity)
                    .collect();
                for entity in ending {
                    match end {
                        TetheredEnd::Dies => {
                            world.entity_mut(entity).insert(TimedDeath::at(now));
                        }
                        TetheredEnd::Leaves => world.end_life(entity, now),
                    }
                }
            }
            Self::Bar {
                player,
                bar,
                change,
            } => PlayerBars::set(world, player, bar, change),
        }
    }
}

/// A unit an end of the tethered reads: its maker's tie, its type and its timed death.
type TetheredUnit<'w> = (Entity, &'w Tethered, &'w UnitType, Option<&'w TimedDeath>);

/// The ties a spawn's unit spawns with: the unit it is stuck to and the unit it is tethered to,
/// when it is, and the level it starts at, when it inherits one.
#[derive(Debug, Clone, Copy)]
struct Ties {
    stuck: Option<Stuck>,
    tethered: Option<Tethered>,
    level: Option<SpawnLevel>,
}

impl Ties {
    /// Spawns `at` with `parts`, the ties and the level, in one move.
    fn spawn(self, world: &mut World, at: SpawnAt, parts: impl Bundle<Effect: NoBundleEffect>) {
        match self.level {
            Some(level) => self.tie(world, at, (parts, level)),
            None => self.tie(world, at, parts),
        }
    }

    /// Spawns `at` with `parts` and the ties, in one move.
    fn tie(self, world: &mut World, at: SpawnAt, parts: impl Bundle<Effect: NoBundleEffect>) {
        match (self.stuck, self.tethered) {
            (None, None) => Spawner::spawn(world, at, parts),
            (Some(stuck), None) => Spawner::spawn(world, at, (parts, stuck)),
            (None, Some(tethered)) => Spawner::spawn(world, at, (parts, tethered)),
            (Some(stuck), Some(tethered)) => Spawner::spawn(world, at, (parts, stuck, tethered)),
        };
    }
}
