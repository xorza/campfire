use bevy_ecs::query::With;
use bevy_ecs::system::{Commands, Res, Single};
use bevy_ecs::world::World;
use campfire_host::{PaceSpeed, ServerRate, ServerRateRefused};
use campfire_log::LogEvent;
use campfire_net_connection::Client;
use campfire_net_messages::MessageReceiver;
use campfire_sim::MatchRate;

use crate::local_pace::ClockRate;

/// A client's rate, its server's (08-sessions.md, A server plays at the rate it sustains, and its
/// clients at its rate).
#[derive(Debug)]
pub(super) struct ClientPace;

impl ClientPace {
    /// Runs the client's timelines at the last rate its server told it this frame, from the next
    /// frame on; a rate past its session's at the fastest speed, which no server runs at, is
    /// refused.
    pub(super) fn follow(
        mut receiver: Single<'_, '_, &mut MessageReceiver<ServerRate>, With<Client>>,
        session: Res<'_, MatchRate>,
        mut commands: Commands<'_, '_>,
    ) {
        let Some(told) = receiver.receive().last() else {
            return;
        };
        let rate = told.rate();
        if rate > PaceSpeed::Fastest.rate(session.rate()) {
            ServerRateRefused {
                ticks: rate.ticks(),
                seconds: rate.seconds(),
            }
            .log();
            return;
        }
        commands.queue(move |world: &mut World| {
            ClockRate::set(world, rate);
        });
    }
}

#[cfg(test)]
mod tests;
