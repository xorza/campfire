//! The interpolation timeline, which trails the newest state the client can hold by a delay that
//! the sender's replication interval sets: a sender announces it in its `SenderHello` when it
//! connects.
use core::time::Duration;

use bevy_ecs::prelude::*;
use campfire_net_core::TickInstant;
use campfire_net_core::TickSpan;
use campfire_net_sync::Deficit;
use campfire_net_sync::SyncAdjustment;
use campfire_net_sync::SyncController;
use campfire_net_sync::SyncSetup;
use tracing::trace;

/// The timeline the interpolation histories are sampled at: it trails the remote timeline at a
/// speed its sync controls, apart from the local one (11-net-stack/time.md, Two estimates of one
/// link keep two promises).
#[derive(Debug, Resource, Default)]
pub struct InterpolationTimeline {
    now: TickInstant,
    /// The interval its link's sender replicates at, or `None` until the sender's hello says it:
    /// the timeline has no objective before (11-net-stack/time.md, The interpolation objective is
    /// anchored to the newest data).
    remote_send_interval: Option<Duration>,
    controller: SyncController,
}

impl InterpolationTimeline {
    /// The instant the histories are sampled at.
    pub const fn now(&self) -> TickInstant {
        self.now
    }

    /// Whether the timeline took its first sync since the link connected.
    pub const fn is_synced(&self) -> bool {
        self.controller.is_synced()
    }

    /// The speed the timeline advances at, relative to the app's clock.
    pub const fn relative_speed(&self) -> f32 {
        self.controller.relative_speed()
    }

    pub(crate) const fn remote_send_interval(&self) -> Option<Duration> {
        self.remote_send_interval
    }

    pub(crate) const fn set_remote_send_interval(&mut self, interval: Duration) {
        self.remote_send_interval = Some(interval);
    }

    pub(crate) fn advance(&mut self, by: TickSpan) {
        self.now = self.now + by;
    }

    /// Takes a sample of the timeline against its `objective`: it moves there at the first
    /// sample and past the largest error, and else slews on either side, as a step would show as
    /// a jump and a presentation behind only shows older states.
    pub(crate) fn sync(&mut self, setup: &SyncSetup, objective: TickInstant) {
        let adjustment = self
            .controller
            .correct(setup, Deficit::Slew, self.now - objective);
        trace!(now = ?self.now, ?objective, ?adjustment, "interpolation timeline sync sample");
        if adjustment == SyncAdjustment::Resync {
            self.now = objective;
        }
    }

    /// Resets the synchronization controller, and keeps the presentation cursor and the send
    /// interval, which a link that stays keeps.
    pub(crate) fn reset(&mut self) {
        self.controller.reset();
    }

    /// Resets the timeline for a new link: the controller, the presentation cursor and the remote
    /// send interval the previous link advertised.
    pub(crate) fn reset_link(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
impl InterpolationTimeline {
    /// A timeline that samples the histories at `now`.
    pub(crate) fn at(now: TickInstant) -> Self {
        Self {
            now,
            ..Self::default()
        }
    }

    pub(crate) const fn set_now(&mut self, now: TickInstant) {
        self.now = now;
    }
}

#[cfg(test)]
mod tests;
