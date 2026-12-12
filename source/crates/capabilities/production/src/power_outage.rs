use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_players::Player;
use campfire_sim::SimComponent;
use campfire_states::{NotSent, Replication};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// A player's power cut: the first tick its units give power again, as a sabotage of a power plant
/// cuts it (capture-hack-and-sabotage.md, A sabotage cuts its player's power). State, on the
/// player's entity, from an outage on; the count reads it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PowerOutage {
    ends: Tick,
}

impl PowerOutage {
    pub(crate) const fn until(ends: Tick) -> Self {
        Self { ends }
    }

    /// Whether it cuts the power of the tick that starts at `now`.
    pub(crate) fn cuts(self, now: Tick) -> bool {
        now < self.ends
    }

    /// The outage of the later end of it and `other`, as a second outage within the first never
    /// shortens it.
    pub(crate) fn joined(self, other: Self) -> Self {
        Self {
            ends: self.ends.max(other.ends),
        }
    }
}

impl SimComponent for PowerOutage {
    const NAME: &'static str = "production.power_outage";
    type Host = Player;

    // Any tick ends an outage.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for PowerOutage {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
