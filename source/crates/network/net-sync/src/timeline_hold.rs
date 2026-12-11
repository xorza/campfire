use bevy_ecs::resource::Resource;

/// Whether the client's local timeline runs or holds, which prediction sets and the sync applies
/// as the virtual time's speed, its one writer: a client held at its rollback window's edge runs
/// no tick until its server's ticks come back (11-net-stack/time.md, A client predicts no further
/// than its rollback window).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TimelineHold {
    /// The timeline runs at the sync's speed.
    #[default]
    Runs,
    /// The timeline stands: the virtual time runs at no speed.
    Held,
}
