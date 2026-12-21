use bevy::app::{App, AppExit, Last};
use bevy::ecs::message::MessageWriter;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::Res;
use campfire_host::JoinState;
use campfire_threads::WorkerWatch;
use tracing::error;

/// A client's sight of the thread of the server its process runs, a local or a hosted one: a
/// server that ended before its player left, as one whose storage failed, comes back by no retry
/// of the link, so its client ends with it at once, where a server elsewhere is waited for
/// through its grace period.
#[derive(Resource, Debug)]
pub(crate) struct ServerWatch(WorkerWatch);

impl ServerWatch {
    /// Watches `watch`, the server's thread, in each frame of `app`.
    pub(crate) fn install(app: &mut App, watch: WorkerWatch) {
        app.insert_resource(Self(watch));
        app.add_systems(Last, Self::end_with_server);
    }

    /// Ends the client with failure once its server's thread ended while the player has not
    /// left: a server ends by itself after its last player's leave, which is no failure.
    fn end_with_server(
        watch: Res<'_, Self>,
        state: Res<'_, JoinState>,
        mut exit: MessageWriter<'_, AppExit>,
    ) {
        if watch.0.ended() && !state.is_left() {
            error!("the client's own server ended, so the client stops");
            exit.write(AppExit::error());
        }
    }
}

#[cfg(test)]
mod tests;
