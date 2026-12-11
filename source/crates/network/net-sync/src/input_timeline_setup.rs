use bevy_ecs::prelude::*;
use bevy_reflect::Reflect;
use campfire_net_core::{NetTick, PositiveTickSpan};

use crate::input_delay_setup::InputDelaySetup;
use crate::sync_setup::{SyncMargins, SyncSetup};

/// The settings shared by local clock synchronization and input scheduling (11-net-stack/time.md,
/// An input leads by one margin for each reason).
///
/// Input delay is part of the clock objective because it affects how far
/// the local simulation must lead the remote simulation.
#[derive(Debug, Resource, Reflect)]
pub struct InputTimelineSetup {
    pub(crate) sync: SyncSetup,
    pub(crate) input_delay_setup: InputDelaySetup,
}

impl InputTimelineSetup {
    /// The client's rollback window: the most ticks it predicts past the newest tick of its
    /// server's packets, and the most a rollback goes back (11-net-stack/time.md, A client
    /// predicts no further than its rollback window).
    #[inline]
    pub const fn max_predicted_ticks(&self) -> u16 {
        self.input_delay_setup.max_predicted_ticks()
    }

    /// The oldest tick a rollback from `now` may restore.
    pub fn oldest_rollback_tick(&self, now: NetTick) -> NetTick {
        now - u32::from(self.max_predicted_ticks())
    }
}

impl Default for InputTimelineSetup {
    /// No tail margin: the objective's pipeline tick already makes an input reach the server
    /// before the server simulates its tick, as Netcode for Entities' 2-tick command slack does
    /// with the sync deadband.
    fn default() -> Self {
        Self {
            sync: SyncSetup::from(SyncMargins {
                jitter_margin: PositiveTickSpan::from_ticks(0),
                ..SyncMargins::default()
            }),
            input_delay_setup: InputDelaySetup::no_input_delay(),
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::input_delay_setup::InputDelaySetup;
    use crate::input_timeline_setup::InputTimelineSetup;
    use crate::sync_setup::SyncSetup;

    impl InputTimelineSetup {
        #[must_use]
        pub const fn with_input_delay(mut self, input_delay: InputDelaySetup) -> Self {
            self.input_delay_setup = input_delay;
            self
        }

        #[must_use]
        pub const fn with_sync_setup(mut self, sync_setup: SyncSetup) -> Self {
            self.sync = sync_setup;
            self
        }
    }
}
