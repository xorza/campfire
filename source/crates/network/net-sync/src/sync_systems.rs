use bevy_ecs::schedule::SystemSet;

#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub enum SyncSystems {
    /// Synchronize local clocks and cursors to remote timelines using RTT and jitter information,
    /// in `PostUpdate`, while `Time<Virtual>` runs (11-net-stack/time.md, A paused virtual time
    /// takes no sync sample).
    Sync,
}
