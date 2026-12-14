use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::{Tick, Ticks};
use campfire_declarations::ById;
use campfire_math::Vec3;
use campfire_sim::{EntityIndex, SimComponent, SimTick};
use campfire_states::{NotSent, Replication};
use campfire_units::{Tethered, UnitEntity};
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::drive_spec::DriveSpec;
use crate::driven_spec::DrivenSpec;

/// A unit its maker drives, a part of each unit of a type of `driven`, the server's alone
/// (04-capabilities/production.md, A tied unit may be driven): the first tick it goes, where it
/// goes, none until its maker is first moved, the tick of its maker's last move, and whether it
/// goes at its fast step, as `ParticleUplinkCannonUpdate` keeps its beam's destination and its last
/// two clicks.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Driving {
    from: Tick,
    goal: Option<Vec3>,
    last: Option<Tick>,
    fast: bool,
}

impl Driving {
    /// A unit that first goes at `from`, to nowhere yet.
    pub const fn start(from: Tick) -> Self {
        Self {
            from,
            goal: None,
            last: None,
            fast: false,
        }
    }

    /// The drive of the type of the maker of `entity` of `world`; none for a unit tied to none,
    /// or to a maker that is gone or of no drive.
    fn maker_spec(world: &World, entity: Entity) -> Option<DriveSpec> {
        let maker = world.get::<Tethered>(entity)?.maker();
        let maker = world.get_resource::<EntityIndex>()?.get(maker)?;
        let &unit_type = world.get::<UnitType>(maker)?;
        let specs = world.get_resource::<ById<UnitType, DriveSpec>>()?;
        specs.get(unit_type).copied()
    }

    pub const fn goal(self) -> Option<Vec3> {
        self.goal
    }

    pub const fn fast(self) -> bool {
        self.fast
    }

    /// Its maker is moved to `goal` at `now`: it goes there, fast when its maker's last move came
    /// less than `within` ticks before, if it may go fast.
    pub(crate) fn moved(&mut self, goal: Vec3, now: Tick, within: Option<Ticks>) {
        let since = self.last.and_then(|last| now.since(last));
        self.fast = within
            .zip(since)
            .is_some_and(|(within, since)| since < within);
        self.goal = Some(goal);
        self.last = Some(now);
    }

    /// Where it stands after its step of `spec` in `now` from `at`: no further than its step toward
    /// its goal, from its first tick on, or `at`.
    pub(crate) fn step(self, spec: &DriveSpec, at: Vec3, now: Tick) -> Vec3 {
        let Some(goal) = self.goal.filter(|_| self.from <= now) else {
            return at;
        };
        let step = match spec.fast {
            Some(fast) if self.fast => fast.step,
            _ => spec.step,
        };
        at.step_toward(goal, step)
    }
}

impl SimComponent for Driving {
    const NAME: &'static str = "production.driving";
    type Host = UnitEntity;

    // Its type is driven, and it starts within its delay; it goes fast only after a move of its
    // maker, and only by a drive that may while its maker stands; its goal comes with a move.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let delay = world.get::<UnitType>(entity).and_then(|&unit_type| {
            let specs = world.get_resource::<ById<UnitType, DrivenSpec>>()?;
            specs.get(unit_type).map(|spec| spec.delay)
        });
        let now = world.get_resource::<SimTick>().map(|tick| tick.start());
        let started = delay
            .zip(now)
            .is_some_and(|(delay, now)| self.from <= now.after(delay));
        let fast = Self::maker_spec(world, entity).is_none_or(|spec| spec.fast.is_some());
        started
            && (!self.fast || self.last.is_some() && fast)
            && self.goal.is_some() == self.last.is_some()
    }
}

impl Replication for Driving {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
