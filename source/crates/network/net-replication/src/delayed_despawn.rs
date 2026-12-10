use bevy_ecs::prelude::*;
use bevy_replicon::client::confirm_history::ConfirmHistory;
use bevy_replicon::prelude::RepliconTick;
use campfire_net_core::NetTick;

/// A received entity whose server despawned it at [`Self::tick`], kept until the interpolation
/// timeline reaches that tick, as interpolation shows the past.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct DelayedDespawn {
    tick: NetTick,
    /// The confirmed tick of the message that despawned it.
    message_tick: RepliconTick,
}

impl DelayedDespawn {
    pub(crate) const fn new(tick: NetTick, message_tick: RepliconTick) -> Self {
        Self { tick, message_tick }
    }

    /// The server's tick of the despawn.
    pub const fn tick(&self) -> NetTick {
        self.tick
    }

    /// Whether the entity took a message after the one that despawned it. Replicon sends one
    /// despawn for an entity its link stops seeing and for one that is gone, and shows the first
    /// again by writing into the copy the receiver still holds: that copy lives.
    pub fn is_revoked_by(&self, confirmed: &ConfirmHistory) -> bool {
        confirmed.last_tick().is_newer(self.message_tick)
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::delayed_despawn::DelayedDespawn;
    use bevy_replicon::prelude::RepliconTick;
    use campfire_net_core::NetTick;

    impl DelayedDespawn {
        /// A despawn the server made at `tick`, in its message of `message_tick`.
        pub const fn at(tick: NetTick, message_tick: RepliconTick) -> Self {
            Self::new(tick, message_tick)
        }
    }
}
