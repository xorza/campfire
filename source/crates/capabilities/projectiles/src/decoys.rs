use std::mem;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Has, Without};
use bevy_ecs::system::{Local, Query, Res, ResMut};
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_declarations::ById;
use campfire_math::{Num, Rng, RngStream};
use campfire_sim::{
    DueIndex, DueUnit, EntityIndex, IdAllocator, Position, SimComponent, SimRng, SimTick, StableId,
    TimedKept, TimedProcess, TimedRuns,
};
use campfire_states::{NotSent, Replication};
use campfire_units::{Dead, Facing, Lifespan, Owner, SpawnAt, Spawner, TagBook, UnitEntity};
use campfire_values::{Allegiance, TagSet, Team, UnitTags, UnitType};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::decoy_spec::DecoySpec;
use crate::projectile_launches::ProjectileLaunches;

/// The random stream a launch's draw against its target's decoys draws from, for its source in
/// its tick.
const DECOY_STREAM: RngStream = RngStream::new("projectiles.decoy");

/// The decoys of a unit of a type of decoys: how many it threw since they were last refilled, the
/// tick its next volley or its reload is due, if one, and the decoys of its last volley, at most
/// a volley's count, by the order they spawned (projectiles-that-can-be-shot.md, A type may throw
/// decoys). It comes with its unit's spawn, none thrown; its insert hook pushes its unit into the
/// index of the volleys due, a restore's too. State of the server alone.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[component(on_insert = DueIndex::<Self>::pushed)]
pub struct Decoys {
    thrown: u16,
    next: Option<DecoysDue>,
    last: Vec<StableId>,
}

/// What a unit's decoys hold due, at its tick: its next volley, or their reload once it threw
/// them all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum DecoysDue {
    Volley(Tick),
    Reload(Tick),
}

impl DecoysDue {
    /// Its tick.
    const fn at(self) -> Tick {
        match self {
            Self::Volley(at) | Self::Reload(at) => at,
        }
    }
}

impl Decoys {
    /// Gives back every decoy its unit threw, its reload due no more: the contract by which its
    /// home refills them, as Zero Hour's `JetOrHeliTaxiState` reloads a jet's countermeasures as it
    /// taxis to its place (projectiles-that-can-be-shot.md, A type may throw decoys).
    pub const fn refill(&mut self) {
        self.thrown = 0;
        if let Some(DecoysDue::Reload(_)) = self.next {
            self.next = None;
        }
    }

    /// Whether its unit threw any since its home last refilled them.
    pub const fn spent(&self) -> bool {
        self.thrown > 0
    }

    /// The decoys of its last volley.
    pub(crate) fn last(&self) -> &[StableId] {
        &self.last
    }

    /// Draws each of the tick's launches that tracks a unit of a type of decoys, whose tags pass
    /// its `when`, of a projectile type its `fools` selects, while it holds a decoy to throw or
    /// one of its last volley lives: below its chance, the launch turns its delay after, and, when
    /// none of its decoys lives and no volley is due, its first volley comes its latency after,
    /// as Zero Hour's `CountermeasuresBehavior::reportMissileForCountermeasures` draws each
    /// missile fired at its object (projectiles-that-can-be-shot.md, A type may throw decoys).
    /// The launches go by their source's stable id, so each source draws from one stream.
    pub(crate) fn draw(
        (tick, rng, specs, tags, index): (
            Res<'_, SimTick>,
            Res<'_, SimRng>,
            Res<'_, ById<UnitType, DecoySpec>>,
            Res<'_, TagBook>,
            Res<'_, EntityIndex>,
        ),
        (mut launches, mut dues): (ResMut<'_, ProjectileLaunches>, ResMut<'_, DueIndex<Self>>),
        mut targets: Query<'_, '_, (&UnitType, Option<&UnitTags>, &mut Self), Without<Dead>>,
        living: Query<'_, '_, (), Without<Dead>>,
    ) {
        let now = tick.start();
        launches.sort_by_source();
        let mut draws: Option<(StableId, Rng)> = None;
        for launch in &mut *launches {
            let Some(target) = launch.flight.tracked() else {
                continue;
            };
            let Some(entity) = index.get(target) else {
                continue;
            };
            let Ok((&unit_type, target_tags, mut decoys)) = targets.get_mut(entity) else {
                continue;
            };
            let Some(spec) = specs.get(unit_type) else {
                continue;
            };
            let target_tags = target_tags.map_or_else(TagSet::default, |tags| tags.tags);
            if !spec.draws(target_tags) || !spec.fools.selects_tags(tags.own(launch.unit_type)) {
                continue;
            }
            let lives = |decoy: &StableId| index.get(*decoy).is_some_and(|e| living.contains(e));
            let alive = decoys.last.iter().any(lives);
            if decoys.thrown >= spec.total && !alive {
                continue;
            }
            let source = launch.source();
            let stream = match &mut draws {
                Some((drawn, stream)) if *drawn == source => stream,
                _ => &mut draws.insert((source, rng.open(DECOY_STREAM, source))).1,
            };
            if !stream.chance(spec.chance) {
                continue;
            }
            launch.decoyed = Some(now.after(spec.delay));
            if !alive && decoys.next.is_none() {
                let at = now.after(spec.latency);
                decoys.next = Some(DecoysDue::Volley(at));
                dues.push(at, target, entity);
            }
        }
    }

    /// Throws each due volley: of a living unit whose tags pass its type's `throw_when`, as many
    /// units of its decoy as a volley holds and it has left, each of its team and player where it
    /// stands, facing as it faces, and living its decoy's life, its next volley due a volley's time
    /// after while it has decoys left, else, for a type that reloads, its reload its reload's time
    /// after; a unit whose tags do not pass throws none, and its volleys stop until a launch draws
    /// again, as Zero Hour's `CountermeasuresBehavior::update` launches a volley only while its
    /// object `isAirborneTarget`. A due reload refills them (projectiles-that-can-be-shot.md, A
    /// type may throw decoys).
    pub(crate) fn throw(world: &mut World, mut due: Local<'_, Vec<DueUnit>>) {
        let now = world.resource::<SimTick>().start();
        due.clear();
        world
            .resource_mut::<DueIndex<Self>>()
            .take_due(now, &mut due);
        for &DueUnit { id, entity } in &*due {
            let Ok(thrower) = world.get_entity(entity) else {
                continue;
            };
            let (Some(&unit_type), Some(decoys), false) = (
                thrower.get::<UnitType>(),
                thrower.get::<Self>(),
                thrower.contains::<Dead>(),
            ) else {
                continue;
            };
            let volley = match decoys.next {
                Some(due) if due.at() <= now => matches!(due, DecoysDue::Volley(_)),
                _ => continue,
            };
            if !volley {
                let mut decoys = world.get_mut::<Self>(entity).expect("it holds its decoys");
                decoys.refill();
                continue;
            }
            let spec = *world
                .resource::<ById<UnitType, DecoySpec>>()
                .get(unit_type)
                .expect("a unit of decoys is of a type of decoys");
            let tags = thrower
                .get::<UnitTags>()
                .map_or_else(TagSet::default, |tags| tags.tags);
            let count = if spec.throws(tags) {
                (spec.total - decoys.thrown).min(u16::from(spec.volley))
            } else {
                0
            };
            let side = Allegiance {
                team: *thrower.get::<Team>().expect("a unit has a team"),
                owner: thrower.get::<Owner>().map(|owner| owner.player_slot()),
            };
            let position = thrower.get::<Position>().expect("a unit stands").get();
            let angle = thrower
                .get::<Facing>()
                .map_or(Num::ZERO, |facing| facing.degrees());
            let mut last = Vec::new();
            if count > 0 {
                let mut decoys = world.get_mut::<Self>(entity).expect("it holds its decoys");
                last = mem::take(&mut decoys.last);
                last.clear();
                let lifespan = Lifespan::until(now.after(spec.life));
                Spawner::spawn_all(world, |batch| {
                    for _ in 0..count {
                        let id = batch.world().resource_mut::<IdAllocator>().allocate();
                        let at = SpawnAt {
                            id,
                            unit_type: spec.unit,
                            side,
                            position,
                            angle,
                            variation: None,
                        };
                        batch.unit(at, lifespan);
                        last.push(id);
                    }
                });
            }
            let mut decoys = world.get_mut::<Self>(entity).expect("it holds its decoys");
            if count > 0 {
                decoys.thrown += count;
                decoys.last = last;
            }
            let next = match (count > 0, decoys.thrown < spec.total) {
                (false, _) => None,
                (true, true) => Some(DecoysDue::Volley(now.after(spec.every))),
                (true, false) => spec
                    .reload
                    .map(|reload| DecoysDue::Reload(now.after(reload))),
            };
            decoys.next = next;
            if let Some(next) = next {
                world
                    .resource_mut::<DueIndex<Self>>()
                    .push(next.at(), id, entity);
            }
        }
    }
}

/// A unit's volley comes due at its tick, while it lives.
impl TimedProcess for Decoys {
    const RUNS: TimedRuns = TimedRuns::Server;
    const KEPT: TimedKept = TimedKept::BySetters;
    type Parts = (&'static Self, Has<Dead>);
    type Books = ();

    fn due((): &(), (decoys, dead): (&Self, bool)) -> Option<Tick> {
        decoys.next.map(DecoysDue::at).filter(|_| !dead)
    }
}

impl SimComponent for Decoys {
    const NAME: &'static str = "projectiles.decoys";
    type Host = UnitEntity;

    // A unit's decoys are its type's: it threw no more than they hold, its last volley holds no
    // more than one does, and a reload is due only of a type that reloads, once it threw them
    // all; its decode keeps its tick within the limit.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let spec = world.get::<UnitType>(entity).and_then(|&unit_type| {
            world
                .get_resource::<ById<UnitType, DecoySpec>>()?
                .get(unit_type)
        });
        spec.is_some_and(|spec| {
            let reloads = matches!(self.next, Some(DecoysDue::Reload(_)));
            self.thrown <= spec.total
                && self.last.len() <= usize::from(spec.volley)
                && (!reloads || (self.thrown == spec.total && spec.reload.is_some()))
        })
    }
}

impl Replication for Decoys {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use bevy_ecs::world::World;
    use campfire_declarations::ById;
    use campfire_sim::{EntityIndex, StableId};
    use campfire_values::UnitType;

    use crate::Projectiles;
    use crate::decoy_spec::DecoySpec;
    use crate::decoys::Decoys;

    impl Projectiles {
        /// Spends every decoy of the unit `unit`, as though it threw them all.
        pub fn spend_decoys(world: &mut World, unit: StableId) {
            let entity = world.resource::<EntityIndex>().get(unit).unwrap();
            let unit_type = *world.get::<UnitType>(entity).unwrap();
            let specs = world.resource::<ById<UnitType, DecoySpec>>();
            let total = specs.get(unit_type).unwrap().total;
            world.get_mut::<Decoys>(entity).unwrap().thrown = total;
        }
    }
}
