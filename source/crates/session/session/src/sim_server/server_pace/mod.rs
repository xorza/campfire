use std::num::NonZeroU32;

use bevy_app::{App, First, Plugin, Update};
use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::entity::Entity;
use bevy_ecs::resource::Resource;
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_ecs::system::{Query, ResMut};
use bevy_ecs::world::{Ref, World};
use bevy_time::TimeSystems;
use campfire_host::{Pace, ServerRate, SharedPace};
use campfire_math::TickRate;
use campfire_net_messages::MessageSender;

use crate::local_pace::{ClockRate, PaceSystems};
use crate::net_protocol::MatchChannel;
use crate::sim_server::ServerFrameSystems;
use crate::sim_server::seat::Seat;
use crate::sim_server::server_session::replay_match::ReplayMatch;

/// A server's rate: its pace's, the session's `tick_rate` times a local match's speed at most
/// what the server sustains, as its app's load measures it. The server ticks at it and tells each
/// client, which follows it (08-sessions.md, A server plays at the rate it sustains, and its
/// clients at its rate). Its pace is the app's `SharedPace`.
#[derive(Debug)]
pub struct ServerPacePlugin {
    pub tick_rate: TickRate,
}

/// The pace a server follows, of a session at `session`, the rate it sustains, which its load
/// measures and no client reads, the rate it ticks at and the rate it last told its links.
#[derive(Resource, Debug)]
pub(super) struct ServerPace {
    session: TickRate,
    /// None until its load measured one.
    sustained_hz: Option<NonZeroU32>,
    rate: TickRate,
    told: TickRate,
}

impl Plugin for ServerPacePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ServerPace {
            session: self.tick_rate,
            sustained_hz: None,
            rate: self.tick_rate,
            told: self.tick_rate,
        });
        app.add_systems(
            First,
            ServerPace::apply.in_set(PaceSystems).before(TimeSystems),
        );
        app.add_systems(
            Update,
            ServerPace::tell
                .after(ReplayMatch::take_commands)
                .in_set(ServerFrameSystems::Door),
        );
    }
}

impl ServerPace {
    /// The server measured that it sustains `hz`.
    pub(super) const fn sustain(&mut self, hz: NonZeroU32) {
        self.sustained_hz = Some(hz);
    }

    /// The rate `pace` asks of the server's timelines: its speed's of the session's, at most the
    /// rate the server sustains.
    fn asked_rate(&self, pace: &Pace) -> TickRate {
        let speed = pace.speed().rate(self.session);
        self.sustained_hz
            .map_or(speed, |hz| speed.min(TickRate::hertz(hz)))
    }

    /// Ticks at its rate, once it moved, from the frame that starts on.
    fn apply(world: &mut World) {
        let shared = world.resource::<SharedPace>();
        let pace = world.resource::<Self>();
        let rate = pace.asked_rate(&shared.0);
        if rate != pace.rate {
            ClockRate::set(world, rate);
            world.resource_mut::<Self>().rate = rate;
        }
    }

    /// Tells the rate to each link seated in this frame, a player's or a spectator's, and to
    /// every seated link once it moved.
    fn tell(
        mut pace: ResMut<'_, Self>,
        links: Query<'_, '_, (Entity, Ref<'_, Seat>)>,
        mut sender: MessageSender<'_, '_>,
    ) {
        let moved = pace.rate != pace.told;
        pace.told = pace.rate;
        let rate = ServerRate::of(pace.rate);
        for (link, seat) in &links {
            let seated = matches!(*seat, Seat::Player { .. } | Seat::Spectator(_));
            if seated && (moved || seat.is_changed()) {
                sender.send::<_, MatchChannel>(&rate, [link]);
            }
        }
    }
}

#[cfg(test)]
mod tests;
