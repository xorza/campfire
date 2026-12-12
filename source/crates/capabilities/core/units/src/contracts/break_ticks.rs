use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_sim::SimComponent;
use campfire_states::{NotSent, Replication};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::kind::unit_entity::UnitEntity;

/// What a unit of a stealth did, or took, that shows it, which vision reads and the capability
/// that runs each writes: the last tick it fired a shot and the last a strike took its life, as
/// combat deals them, and the last tick a rider of it that fires from it had a target to attack,
/// as interaction finds it (04-capabilities/vision.md, A break comes by a contract).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BreakTicks {
    fired: Option<Tick>,
    struck: Option<Tick>,
    riders_attacking: Option<Tick>,
}

impl BreakTicks {
    /// The last tick it fired a shot.
    pub const fn fired(self) -> Option<Tick> {
        self.fired
    }

    /// The last tick a strike took its life.
    pub const fn struck(self) -> Option<Tick> {
        self.struck
    }

    /// The last tick a rider of it attacked from it.
    pub const fn riders_attacking(self) -> Option<Tick> {
        self.riders_attacking
    }

    /// Records a shot it fired in `now`.
    pub const fn fire(&mut self, now: Tick) {
        self.fired = Some(now);
    }

    /// Records a strike that took its life in `now`.
    pub const fn strike(&mut self, now: Tick) {
        self.struck = Some(now);
    }

    /// Records that a rider of it attacked from it in `now`.
    pub const fn rider_attacks(&mut self, now: Tick) {
        self.riders_attacking = Some(now);
    }
}

impl SimComponent for BreakTicks {
    const NAME: &'static str = "units.break_ticks";
    type Host = UnitEntity;

    // Ticks past, which only show a unit for as long as its stealth's delay after them.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for BreakTicks {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
