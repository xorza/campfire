use bevy_ecs::prelude::*;

/// A client, which `ClientPlugin` starts disconnected unless it comes with a connection state.
#[derive(Debug, Component, Default)]
pub struct Client;
