use bevy_ecs::schedule::SystemSet;

/// System sets for the typed-message pipeline.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub enum MessageSystems {
    /// Receives bytes from the transport, deserializes them into the typed message receivers, and
    /// triggers received events.
    Receive,
    /// Clears what the frame's receivers hold that no system read, in `Last`.
    Clear,
}
