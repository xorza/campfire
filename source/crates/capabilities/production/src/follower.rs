use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::Has;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_declarations::ById;
use campfire_math::Vec3;
use campfire_sim::{DueIndex, SimComponent, SimTick, TimedKept, TimedProcess, TimedRuns};
use campfire_states::{NotSent, Replication};
use campfire_units::{Dead, UnitEntity};
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::follow_spec::FollowSpec;

/// A unit that follows its maker, a part of each unit of a type of `follow`, the server's alone
/// (04-capabilities/production.md, A tied unit may follow its maker): the tick it looks again, and
/// its guard's offset from its maker, none until its first guard move draws one. Its hook pushes
/// its unit into the index of the followers at each insert, a spawn's and a restore's alike.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[component(on_insert = DueIndex::<Self>::pushed)]
pub struct Follower {
    next: Tick,
    offset: Option<Vec3>,
}

impl Follower {
    pub const fn next(self) -> Tick {
        self.next
    }

    pub const fn offset(self) -> Option<Vec3> {
        self.offset
    }

    /// Looks again at `next`.
    pub(crate) const fn wait(&mut self, next: Tick) {
        self.next = next;
    }

    /// Guards at `offset` from its maker.
    pub(crate) const fn guard(&mut self, offset: Vec3) {
        self.offset = Some(offset);
    }
}

/// A living follower is due as its period comes (04-capabilities/00-overview.md, One due index
/// for each timed process).
impl TimedProcess for Follower {
    const RUNS: TimedRuns = TimedRuns::Server;
    const KEPT: TimedKept = TimedKept::BySetters;
    type Parts = (&'static Self, Has<Dead>);
    type Books = ();

    fn due((): &(), (follower, dead): (&Self, bool)) -> Option<Tick> {
        (!dead).then_some(follower.next)
    }
}

impl SimComponent for Follower {
    const NAME: &'static str = "production.follower";
    type Host = UnitEntity;

    // A look comes at most its type's period after the tick that set it, so it comes at most
    // that period after the tick the match runs next; a later tick would keep it from its maker.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let now = world.resource::<SimTick>().start();
        let period = world.get::<UnitType>(entity).and_then(|&unit_type| {
            let book = world.resource::<ById<UnitType, FollowSpec>>();
            Some(book.get(unit_type)?.period)
        });
        period.is_some_and(|period| self.next <= now.after(period))
    }
}

impl Replication for Follower {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
