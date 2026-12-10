use bevy_ecs::prelude::*;
use bevy_reflect::Reflect;

/// A client, which `ClientPlugin` starts disconnected unless it comes with a connection state.
#[derive(Debug, Component, Default, Reflect)]
pub struct Client;
