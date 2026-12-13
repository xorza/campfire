use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::{Tick, Ticks};
use campfire_math::{Num, Vec3};
use campfire_sim::SimComponent;
use campfire_states::{NotSent, Replication};
use campfire_units::UnitEntity;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// A unit's stealth as it runs: the last tick a break of it held, from which its delay counts,
/// and where it stood as the last pass found it, from which its next step counts.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StealthClock {
    exposed: Tick,
    at: Vec3,
}

impl StealthClock {
    /// The clock of a unit that spawns at `at` in `now`, from which its delay counts.
    pub const fn spawned(now: Tick, at: Vec3) -> Self {
        Self { exposed: now, at }
    }

    /// Counts its delay from `until` on, unless a later tick is already counted.
    pub fn expose(&mut self, until: Tick) {
        self.exposed = self.exposed.max(until);
    }

    /// Whether, in `now`, `delay` ticks have passed since a break last held.
    pub fn hides(self, now: Tick, delay: Ticks) -> bool {
        now.since(self.exposed).is_some_and(|since| since >= delay)
    }

    /// Takes `position` as where it stands, and whether it lies past `step` meters from where it
    /// stood.
    pub const fn step_to(&mut self, position: Vec3, step: Num) -> bool {
        let moved = !self.at.within(position, step);
        self.at = position;
        moved
    }
}

impl SimComponent for StealthClock {
    const NAME: &'static str = "vision.stealth_clock";
    type Host = UnitEntity;

    // A tick past and a place in the world, which the core's check of a position bounds.
    fn check(&self, _: &World, _: Entity) -> bool {
        self.at.within_bound()
    }
}

impl Replication for StealthClock {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
