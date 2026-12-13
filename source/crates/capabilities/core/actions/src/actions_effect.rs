use bevy_ecs::bundle::{Bundle, NoBundleEffect};
use bevy_ecs::entity::Entity;
use bevy_ecs::query::Without;
use bevy_ecs::world::World;
use campfire_common::{Tick, Ticks};
use campfire_script::{Effect, EffectKind, Frame};
use campfire_sim::{SimWorld, StableId};
use campfire_units::{Dead, Lifespan, SpawnAt, Spawner, Stuck, Tethered, TimedDeath};
use campfire_values::UnitType;

use crate::tethered_end::TetheredEnd;

/// A change of the match's units a listed effect queued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActionsEffect {
    /// A unit a listed `spawn` makes, `at` its place, of the acting unit's team and player, with
    /// a timed life of `life` when it has one, stuck to the unit `stuck` and tethered to the unit
    /// `tethered` when it is.
    Spawn {
        at: SpawnAt,
        life: Option<SpawnEnd>,
        stuck: Option<Stuck>,
        tethered: Option<Tethered>,
    },
    /// `unit` leaves the match as the tick ends, with no death, unless it is dead or its life
    /// ends sooner (04-capabilities/actions.md, A remove leaves no body).
    Remove { unit: StableId },
    /// Each living unit of `unit_type` tethered to `maker` ends as `end` says: it dies in this
    /// tick's Resolve stage, or the next's once that ran, or leaves as the tick ends, with no
    /// death, unless its end comes sooner (demolitions-and-mines.md, A remote charge waits for its
    /// maker).
    EndTethered {
        maker: StableId,
        unit_type: UnitType,
        end: TetheredEnd,
    },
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
        let now = frame.now();
        match self {
            Self::Spawn {
                at,
                life,
                stuck,
                tethered,
            } => {
                let ties = Ties { stuck, tethered };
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
            Self::Remove { unit } => {
                if let Some(entity) = world.entity_of(unit) {
                    remove(world, entity, now);
                }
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
                        TetheredEnd::Leaves => remove(world, entity, now),
                    }
                }
            }
        }
    }
}

/// A unit an end of the tethered reads: its maker's tie, its type and its timed death.
type TetheredUnit<'w> = (Entity, &'w Tethered, &'w UnitType, Option<&'w TimedDeath>);

/// The ties a spawn's unit spawns with: the unit it is stuck to and the unit it is tethered to,
/// when it is.
#[derive(Debug, Clone, Copy)]
struct Ties {
    stuck: Option<Stuck>,
    tethered: Option<Tethered>,
}

impl Ties {
    /// Spawns `at` with `parts` and the ties, in one move.
    fn spawn(self, world: &mut World, at: SpawnAt, parts: impl Bundle<Effect: NoBundleEffect>) {
        match (self.stuck, self.tethered) {
            (None, None) => Spawner::spawn(world, at, parts),
            (Some(stuck), None) => Spawner::spawn(world, at, (parts, stuck)),
            (None, Some(tethered)) => Spawner::spawn(world, at, (parts, tethered)),
            (Some(stuck), Some(tethered)) => Spawner::spawn(world, at, (parts, stuck, tethered)),
        };
    }
}

/// Ends the life of `entity` with the tick after `now`, unless it is dead or its life ends sooner.
fn remove(world: &mut World, entity: Entity, now: Tick) {
    let ends = now.after(Ticks::new(1));
    let held = world.get::<Lifespan>(entity).map(|life| life.ends());
    if world.get::<Dead>(entity).is_some() || held.is_some_and(|held| held <= ends) {
        return;
    }
    world.entity_mut(entity).insert(Lifespan::until(ends));
}
