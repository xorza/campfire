use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::Has;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_math::Vec3;
use campfire_sim::{DueIndex, SimComponent, StableId, TimedKept, TimedProcess, TimedRuns};
use campfire_states::{NotSent, Replication};
use campfire_units::{Dead, UnitEntity};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::guard_book::GuardBook;

/// The guard a unit with an idle scan keeps, a part of it from its spawn: none, or its post until
/// another order (04-capabilities/control.md, A guard is a standing order at a point).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Guard(Option<GuardPost>);

/// A guard's post: the point it keeps, the targets it takes, and what it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuardPost {
    pub at: Vec3,
    pub targets: GuardTargets,
    pub phase: GuardPhase,
}

/// Which targets a guard takes: every target its type's scan takes, or those of them that hold the
/// engine's `air_target` tag (04-capabilities/control.md, A guard takes every target or air targets
/// only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuardTargets {
    All,
    Air,
}

/// What a guard does: watches its point, at it or on its way back, scanning next at `next_scan`,
/// or chases the target it took until `until`, which a target back in the inner range puts off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GuardPhase {
    Watching { next_scan: Tick },
    Chasing { until: Tick },
}

impl Guard {
    /// No guard.
    pub const NONE: Self = Self(None);

    /// A guard of `at`, taking `targets`, that scans first at `now`.
    pub(crate) const fn at(at: Vec3, targets: GuardTargets, now: Tick) -> Self {
        Self(Some(GuardPost {
            at,
            targets,
            phase: GuardPhase::Watching { next_scan: now },
        }))
    }

    pub const fn post(self) -> Option<GuardPost> {
        self.0
    }

    /// Gives the unit `id`, of `entity`, the guard `guard`, due at once while it keeps a post: on
    /// the server alone, which holds the guard's index, as the guard is its own
    /// (04-capabilities/control.md, The guard is the server's, as the idle scan is).
    pub(crate) fn keep(world: &mut World, id: StableId, entity: Entity, guard: Self) {
        let Some(mut index) = world.get_resource_mut::<DueIndex<Self>>() else {
            return;
        };
        if guard.0.is_some() {
            index.push(Tick::ZERO, id, entity);
        }
        if let Some(mut kept) = world.get_mut::<Self>(entity) {
            kept.set_if_neq(guard);
        }
    }

    /// Sets the phase of the post it keeps.
    pub(crate) const fn set_phase(&mut self, phase: GuardPhase) {
        let post = self.0.as_mut().expect("a guard keeps a post");
        post.phase = phase;
    }

    /// The tick the guard's unit is due at: a watch's next scan; at once while it chases, as a
    /// restore must find it in each tick of its chase.
    const fn due(self) -> Option<Tick> {
        match self.0 {
            Some(GuardPost {
                phase: GuardPhase::Watching { next_scan },
                ..
            }) => Some(next_scan),
            Some(GuardPost {
                phase: GuardPhase::Chasing { .. },
                ..
            }) => Some(Tick::ZERO),
            None => None,
        }
    }
}

/// The living units that guard: each is due at its next scan while it watches, and in each tick
/// while it chases, as `Guarding::watch` checks its target against its post.
impl TimedProcess for Guard {
    const RUNS: TimedRuns = TimedRuns::Server;
    const KEPT: TimedKept = TimedKept::BySetters;
    type Parts = (&'static Self, Has<Dead>);
    type Books = ();

    fn due((): &(), (guard, dead): (&Self, bool)) -> Option<Tick> {
        guard.due().filter(|_| !dead)
    }
}

impl SimComponent for Guard {
    const NAME: &'static str = "orders.guard";
    type Host = UnitEntity;

    // Its point lies within the world's bound, as a place does, in a mode that keeps guards.
    fn check(&self, world: &World, _: Entity) -> bool {
        let guards = world
            .get_resource::<GuardBook>()
            .is_some_and(|book| book.0.is_some());
        self.0.is_none_or(|post| guards && post.at.within_bound())
    }
}

/// The server's, as the scan is (04-capabilities/control.md, The scan is the server's): a client
/// sees what the guard does through the target and the walk it sets.
impl Replication for Guard {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
