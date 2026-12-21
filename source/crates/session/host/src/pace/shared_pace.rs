use std::sync::Arc;

use bevy_ecs::resource::Resource;

use crate::pace::Pace;

/// An app's one handle on the pace of its match, which a local match shares with the thread
/// that runs its client or its server; every system of the app reads the pace through it
/// (08-sessions.md, A server plays at the rate it sustains, and its clients at its rate).
#[derive(Resource, Debug, Clone, Default)]
pub struct SharedPace(pub Arc<Pace>);
