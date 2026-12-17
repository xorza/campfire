use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::system::{Local, SystemState};
use bevy_ecs::world::World;
use campfire_actions::ActionSlots;
use campfire_common::Tick;
use campfire_declarations::ById;
use campfire_math::Num;
use campfire_sim::{
    DueIndex, DueUnit, IdAllocator, Position, Removals, SimComponent, SimTick, SimWorld, StableId,
    TimedKept, TimedProcess, TimedRuns,
};
use campfire_states::{NotSent, Replication};
use campfire_units::{
    BuildTarget, Dead, Deaths, Facing, Owner, SpawnAt, Spawner, StatusTags, UnitEntity, UnitsWorld,
};
use campfire_values::{Allegiance, Team, UnitType};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::Production;
use crate::builder::{BuildOrder, Builder};
use crate::construction::{Construction, NewSite};
use crate::rebuild_of::RebuildOf;
use crate::rebuild_spec::RebuildSpec;
use crate::site::Site;

/// A unit's rebuild, a part of each unit of a type of `rebuild`, the server's alone
/// (04-capabilities/production.md, A hole rebuilds its building): no site stands and its builder
/// comes at `due`; its builder builds its site; or its site stands and its builder comes back at
/// `due`, as `RebuildHoleBehavior` keeps its worker's wait, its worker and what it reconstructs.
/// Its hook pushes its unit into the index of the rebuilds due at each insert, a restore's too, and
/// each change inserts it again.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(on_insert = DueIndex::<Self>::pushed)]
pub enum Rebuilding {
    Waiting { due: Tick },
    Building { site: StableId, builder: StableId },
    Resuming { site: StableId, due: Tick },
}

impl Rebuilding {
    /// The tick its builder comes; none while one builds.
    const fn due(self) -> Option<Tick> {
        match self {
            Self::Waiting { due } | Self::Resuming { due, .. } => Some(due),
            Self::Building { .. } => None,
        }
    }

    /// The site that stands; none while it waits for its first.
    const fn site(self) -> Option<StableId> {
        match self {
            Self::Waiting { .. } => None,
            Self::Building { site, .. } | Self::Resuming { site, .. } => Some(site),
        }
    }

    /// Its builder; none while it waits for one.
    const fn builder(self) -> Option<StableId> {
        match self {
            Self::Building { builder, .. } => Some(builder),
            Self::Waiting { .. } | Self::Resuming { .. } => None,
        }
    }

    /// The rebuild that starts as a unit of `spec` spawns at `now`.
    pub(crate) const fn start(spec: &RebuildSpec, now: Tick) -> Self {
        Self::Waiting {
            due: now.after(spec.delay),
        }
    }

    /// Follows the tick's deaths, in the order they came: a rebuilding unit's ends its rebuild and
    /// takes its builder out of the match, and leaves its site, as `RebuildHoleBehavior::onDie`
    /// destroys its worker; a builder's waits for the next, which comes back to the site its
    /// spec's time later; and a site's takes its builder out of the match and waits for a builder
    /// to place another, as `newWorkerRespawnProcess` starts its wait again. Each death costs a
    /// look of its own.
    pub(crate) fn follow_deaths(world: &mut World, mut fallen: Local<'_, Vec<StableId>>) {
        let Some(deaths) = world.get_resource::<Deaths>() else {
            return;
        };
        fallen.clear();
        fallen.extend(deaths.iter().map(|death| death.fallen.id));
        let now = world.resource::<SimTick>().start();
        for &id in &*fallen {
            let Some(entity) = world.entity_of(id) else {
                continue;
            };
            if let Some(rebuilding) = world.entity_mut(entity).take::<Self>() {
                if let Some(builder) = rebuilding.builder() {
                    Self::take_out(world, builder, now);
                }
                continue;
            }
            let Some(&RebuildOf(rebuilt)) = world.get::<RebuildOf>(entity) else {
                continue;
            };
            let Some((hole, rebuilding)) = Self::living(world, rebuilt) else {
                continue;
            };
            let delay = Self::spec(world, hole).delay;
            let next = match rebuilding {
                Self::Building { site, builder } if builder == id => Self::Resuming {
                    site,
                    due: now.after(delay),
                },
                Self::Building { site, builder } if site == id => {
                    Self::take_out(world, builder, now);
                    Self::Waiting {
                        due: now.after(delay),
                    }
                }
                Self::Resuming { site, .. } if site == id => Self::Waiting {
                    due: now.after(delay),
                },
                Self::Waiting { .. } | Self::Building { .. } | Self::Resuming { .. } => continue,
            };
            Self::set(world, hole, next);
        }
    }

    /// Takes each rebuilding unit whose site completed since the last run out of the match with
    /// its builder, with no death, as `RebuildHoleBehavior::update` destroys its hole and its
    /// worker as its reconstruction completes; the building keeps nothing of its rebuild.
    pub(crate) fn complete(
        world: &mut World,
        removed: &mut SystemState<Removals<'_, '_, Site>>,
        mut completed: Local<'_, Vec<Entity>>,
    ) {
        completed.clear();
        completed.extend(
            removed
                .get_mut(world)
                .expect("the removed sites are always valid")
                .read(),
        );
        let now = world.resource::<SimTick>().start();
        for &entity in &*completed {
            let Ok(building) = world.get_entity(entity) else {
                continue;
            };
            if building.contains::<Dead>() {
                continue;
            }
            let Some(&RebuildOf(rebuilt)) = building.get::<RebuildOf>() else {
                continue;
            };
            let id = *building.get::<StableId>().expect("a unit has an id");
            world.entity_mut(entity).remove::<RebuildOf>();
            let Some((hole, rebuilding)) = Self::living(world, rebuilt) else {
                continue;
            };
            if rebuilding.site() != Some(id) {
                continue;
            }
            if let Some(builder) = rebuilding.builder() {
                Self::take_out(world, builder, now);
            }
            world.end_life(hole, now);
        }
    }

    /// Brings the builder of each rebuild the index holds due, of a unit that lives and has an
    /// owner, in a buffer it keeps: it spawns for the unit's player at its place, holding
    /// `rebuilder`, which no player selects, and builds its
    /// site, or first places one at the unit's place and facing, for nothing, with no check of the
    /// place, as `WorkerAIUpdate::construct` places a rebuild; the unit holds `rebuilding` while
    /// the site stands. A unit of no owner ends its rebuild and rebuilds nothing, as
    /// `RebuildHoleExposeDie` leaves no hole of a neutral player; a unit gone is passed over.
    pub(crate) fn bring(world: &mut World, mut due: Local<'_, Vec<DueUnit>>) {
        let now = world.resource::<SimTick>().start();
        due.clear();
        world
            .resource_mut::<DueIndex<Self>>()
            .take_due(now, &mut due);
        for &DueUnit { id, entity } in &*due {
            let Ok(unit) = world.get_entity(entity) else {
                continue;
            };
            let Some(&rebuilding) = unit.get::<Self>() else {
                continue;
            };
            let Some(owner) = unit.get::<Owner>().copied() else {
                world.entity_mut(entity).remove::<Self>();
                continue;
            };
            // The index holds a unit at the earliest tick it was pushed at, so a wait set again
            // later comes due early, and goes back in at its own tick.
            match rebuilding.due() {
                None => continue,
                Some(later) if later > now => {
                    world
                        .resource_mut::<DueIndex<Self>>()
                        .push(later, id, entity);
                    continue;
                }
                Some(_) => {}
            }
            let spec = *Self::spec(world, entity);
            let unit = world.entity(entity);
            let side = Allegiance {
                team: *unit.get::<Team>().expect("a unit stands on a team"),
                owner: Some(owner.player_slot()),
            };
            let position = unit.get::<Position>().expect("a unit stands").get();
            let angle = unit
                .get::<Facing>()
                .map_or(Num::ZERO, |facing| facing.degrees());
            let builder_id = world.resource_mut::<IdAllocator>().allocate();
            let at = SpawnAt {
                id: builder_id,
                unit_type: spec.builder,
                side,
                position,
                angle,
                variation: None,
            };
            let builder = Spawner::spawn(world, at, RebuildOf(id));
            let mut status = world
                .get_mut::<StatusTags>(builder)
                .expect("a unit has its status");
            *status = status.turned(Production::REBUILDER, true);
            let site = match rebuilding.site() {
                Some(site) => site,
                None => Self::place(world, &spec, builder, at),
            };
            let order = BuildOrder {
                slot: spec.slot,
                target: BuildTarget::Site(site),
            };
            Builder::set_in(world, builder, Some(order));
            let building = Self::Building {
                site,
                builder: builder_id,
            };
            Self::set(world, entity, building);
        }
    }

    /// Places the site of `spec`'s type for the builder of `builder`, which spawned as `at` says,
    /// at its place and facing, for nothing, tied to the unit the builder is tied to; its id.
    fn place(world: &mut World, spec: &RebuildSpec, builder: Entity, at: SpawnAt) -> StableId {
        let rebuilt = *world
            .get::<RebuildOf>(builder)
            .expect("a builder of a rebuild");
        let rank = world
            .get::<ActionSlots>(builder)
            .and_then(|slots| slots.slot(spec.slot))
            .and_then(|slot| slot.rank)
            .expect("a builder's build is learned as it spawns");
        let id = world.resource_mut::<IdAllocator>().allocate();
        let site_at = SpawnAt {
            id,
            unit_type: spec.unit_type,
            ..at
        };
        let site = NewSite {
            action: spec.action,
            rank,
            paid: &[],
            builder: at.id,
        };
        Construction::place_site(world, site_at, site, rebuilt);
        id
    }

    /// The entity of the unit `id` and its rebuild, while it lives and rebuilds.
    fn living(world: &World, id: StableId) -> Option<(Entity, Self)> {
        let entity = world.entity_of(id)?;
        let unit = world.entity(entity);
        let rebuilding = *unit.get::<Self>()?;
        (!unit.contains::<Dead>()).then_some((entity, rebuilding))
    }

    /// The rebuild of the type of the unit of `entity`.
    fn spec(world: &World, entity: Entity) -> &RebuildSpec {
        let unit_type = world.get::<UnitType>(entity).expect("a unit has a type");
        let specs = world.resource::<ById<UnitType, RebuildSpec>>();
        specs
            .get(*unit_type)
            .expect("a rebuilding unit's type rebuilds")
    }

    /// Sets the rebuild of the unit of `entity` to `rebuilding`, which pushes it into the index at
    /// its due tick, and turns its `rebuilding` tag on while a site stands.
    fn set(world: &mut World, entity: Entity, rebuilding: Self) {
        let mut unit = world.entity_mut(entity);
        unit.insert(rebuilding);
        let mut status = unit.get_mut::<StatusTags>().expect("a unit has its status");
        let turned = status.turned(Production::REBUILDING, rebuilding.site().is_some());
        if *status != turned {
            *status = turned;
        }
    }

    /// Takes the unit `id` out of the match as the tick that starts at `now` ends, with no death.
    fn take_out(world: &mut World, id: StableId, now: Tick) {
        if let Some(entity) = world.entity_of(id) {
            world.end_life(entity, now);
        }
    }
}

/// A rebuild comes due as its builder comes.
impl TimedProcess for Rebuilding {
    const RUNS: TimedRuns = TimedRuns::Server;
    const KEPT: TimedKept = TimedKept::BySetters;
    type Parts = &'static Self;
    type Books = ();

    fn due((): &(), rebuilding: &Self) -> Option<Tick> {
        rebuilding.due()
    }
}

impl SimComponent for Rebuilding {
    const NAME: &'static str = "production.rebuilding";
    type Host = UnitEntity;

    // Its unit's type rebuilds, and it holds `rebuilding` exactly while a site stands.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let rebuilds = world.get::<UnitType>(entity).is_some_and(|&unit_type| {
            world
                .get_resource::<ById<UnitType, RebuildSpec>>()
                .is_some_and(|specs| specs.get(unit_type).is_some())
        });
        let tagged = world
            .get::<StatusTags>(entity)
            .is_some_and(|status| status.get().contains(Production::REBUILDING.tag()));
        rebuilds && tagged == self.site().is_some()
    }
}

impl Replication for Rebuilding {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
