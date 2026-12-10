use bevy_ecs::prelude::Resource;
use bevy_ecs::system::Res;
use campfire_net_core::NetTick;

/// Application-global resource present while the simulation is being rolled back: the tick the
/// predicted state is restored to, from which the replay runs each tick to the present. It is
/// made inside its window alone, so a replay never moves the timeline forward nor runs more
/// ticks than the histories hold (11-net-stack/replication.md, A rollback is made inside its
/// window).
///
/// It lives in the timeline crate, which each layer that behaves differently during a rollback
/// already depends on.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rollback {
    to: NetTick,
}

impl Rollback {
    /// The rollback from `now` to the end of `to`; none for a tick after `now`, which did not
    /// run, or one more than `max_ticks` before it.
    pub fn within(to: NetTick, now: NetTick, max_ticks: u16) -> Option<Self> {
        (0..=i32::from(max_ticks))
            .contains(&(now - to))
            .then_some(Self { to })
    }

    /// The tick the predicted state is restored to the end of.
    pub const fn tick(&self) -> NetTick {
        self.to
    }

    /// The run condition that the app is rolling back.
    pub const fn is_active(rollback: Option<Res<'_, Self>>) -> bool {
        rollback.is_some()
    }
}

#[cfg(test)]
mod tests;
