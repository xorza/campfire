use core::time::Duration;

use bevy::app::{App, AppExit, Plugin, Update};
use bevy::ecs::message::{MessageReader, MessageWriter};
use bevy::ecs::query::{Has, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::time::{Real, Time};
use bevy::window::WindowCloseRequested;
use campfire_net_connection::{Client, Disconnected};
use campfire_session::LeaveRequest;

/// The longest the app stays after its window closed for the server to end its link: a round
/// trip and a frame of each end, with room. Past it the server holds the player slot for its
/// grace period, as it does for a client that drops.
const LEAVE_WAIT: Duration = Duration::from_secs(1);

/// A closed window leaves its match (08-sessions.md, A closed window leaves its match): the
/// window goes at once, the client tells its server that the player leaves, as a bot's script
/// does at its end, and the app ends once the server ended the link, or after `LEAVE_WAIT`.
#[derive(Debug)]
pub(crate) struct WindowLeavePlugin;

/// The player closed the window, at `since` of the app's real time.
#[derive(Resource, Debug)]
struct WindowClosed {
    since: Duration,
}

impl Plugin for WindowLeavePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (Self::closed, Self::leave));
    }
}

impl WindowLeavePlugin {
    /// Asks the client to leave as the player closes the window, once.
    fn closed(
        mut requests: MessageReader<'_, '_, WindowCloseRequested>,
        closed: Option<Res<'_, WindowClosed>>,
        time: Res<'_, Time<Real>>,
        mut commands: Commands<'_, '_>,
    ) {
        if requests.read().last().is_none() || closed.is_some() {
            return;
        }
        commands.insert_resource(WindowClosed {
            since: time.elapsed(),
        });
        commands.insert_resource(LeaveRequest);
    }

    /// Ends the app once the client's link is down, as the server ends it at the leave, or the
    /// wait passed.
    fn leave(
        closed: Option<Res<'_, WindowClosed>>,
        time: Res<'_, Time<Real>>,
        clients: Query<'_, '_, Has<Disconnected>, With<Client>>,
        mut exit: MessageWriter<'_, AppExit>,
    ) {
        let Some(closed) = closed else {
            return;
        };
        let down = clients.iter().all(|disconnected| disconnected);
        if down || time.elapsed().saturating_sub(closed.since) >= LEAVE_WAIT {
            exit.write(AppExit::Success);
        }
    }
}

#[cfg(test)]
mod tests;
