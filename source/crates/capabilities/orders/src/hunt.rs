use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::Has;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_sim::{DueIndex, SimComponent, StableId, TimedKept, TimedProcess, TimedRuns};
use campfire_states::{NotSent, Replication};
use campfire_units::{Dead, RegionBook, UnitEntity};
use campfire_values::RegionId;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::hunt_book::HuntBook;

/// The hunt a unit with an idle scan keeps, a part of it from its spawn: none, or when and where it
/// next seeks a target, until another order (04-capabilities/control.md, A hunt seeks the nearest
/// enemy anywhere).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Hunt(Option<Seeking>);

/// A hunt under way: the tick it next seeks a target at, and the region it keeps to, none for the
/// whole map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seeking {
    pub next: Tick,
    pub region: Option<RegionId>,
}

impl Hunt {
    /// No hunt.
    pub const NONE: Self = Self(None);

    /// A hunt within `region`, or anywhere for none, that seeks next at `next`.
    pub(crate) const fn at(next: Tick, region: Option<RegionId>) -> Self {
        Self(Some(Seeking { next, region }))
    }

    /// Whether a unit may hunt within `region`, or anywhere for none: the mode keeps hunts, and
    /// a region is the map's.
    pub(crate) fn admits(world: &World, region: Option<RegionId>) -> bool {
        let hunts = world
            .get_resource::<HuntBook>()
            .is_some_and(|book| book.0.is_some());
        let regions = world.resource::<RegionBook>();
        hunts && region.is_none_or(|region| regions.get(region).is_some())
    }

    /// What it seeks next; none for no hunt.
    pub const fn seeking(self) -> Option<Seeking> {
        self.0
    }

    /// Gives the unit `id`, of `entity`, the hunt `hunt`, due at once while it hunts: on the server
    /// alone, which holds the hunt's index, as the hunt is its own (04-capabilities/control.md, The
    /// scan is the server's).
    pub(crate) fn keep(world: &mut World, id: StableId, entity: Entity, hunt: Self) {
        let Some(mut index) = world.get_resource_mut::<DueIndex<Self>>() else {
            return;
        };
        if hunt.0.is_some() {
            index.push(Tick::ZERO, id, entity);
        }
        if let Some(mut kept) = world.get_mut::<Self>(entity) {
            kept.set_if_neq(hunt);
        }
    }
}

/// The living units that hunt: each is due at its next seek.
impl TimedProcess for Hunt {
    const RUNS: TimedRuns = TimedRuns::Server;
    const KEPT: TimedKept = TimedKept::BySetters;
    type Parts = (&'static Self, Has<Dead>);
    type Books = ();

    fn due((): &(), (hunt, dead): (&Self, bool)) -> Option<Tick> {
        hunt.0.filter(|_| !dead).map(|seeking| seeking.next)
    }
}

impl SimComponent for Hunt {
    const NAME: &'static str = "orders.hunt";
    type Host = UnitEntity;

    // A unit hunts only in a mode that keeps hunts, and within a region of the map.
    fn check(&self, world: &World, _: Entity) -> bool {
        self.0
            .is_none_or(|seeking| Self::admits(world, seeking.region))
    }
}

/// The server's, as the scan is: a client sees what the hunt does through the target it sets.
impl Replication for Hunt {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
