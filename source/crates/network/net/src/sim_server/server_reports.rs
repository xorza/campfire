use bevy_ecs::query::Added;
use bevy_ecs::system::{Query, Res};
use bevy_time::{Real, Time, Virtual};
use campfire_common::Tick;
use campfire_host::{MatchEnded, TicksCaughtUp, TimeDropped, UnitDied};
use campfire_log::LogEvent;
use campfire_mode::MatchEnd;
use campfire_runner::Session;
use campfire_sim::SimTick;
use campfire_units::Deaths;

use crate::sim_server::server_session::ServerSession;

/// What the server logs of a frame and of the tick it ran.
#[derive(Debug)]
pub(super) struct ServerReports;

impl ServerReports {
    /// Logs the ticks of a frame that ran more than one, from the next tick as it started.
    pub(super) fn catch_up(session: Res<'_, Session>, server: Res<'_, ServerSession>) {
        let ServerSession::Live(live) = &*server else {
            panic!("a live match's system runs while one runs");
        };
        if let Some(caught_up) = TicksCaughtUp::of(live.frame_start(), session.log().next_tick()) {
            caught_up.log();
        }
    }

    /// Logs the time this frame dropped past the most a frame may advance.
    pub(super) fn dropped_time(real: Res<'_, Time<Real>>, virtual_time: Res<'_, Time<Virtual>>) {
        if let Some(dropped) = TimeDropped::of(real.delta(), virtual_time.max_delta()) {
            dropped.log();
        }
    }

    /// Logs each unit that died in the tick just run, from combat's record of the tick's deaths,
    /// which still names a unit that despawned as it died. A match that ended runs no damage, and its
    /// record holds an older tick, which is logged already.
    pub(super) fn deaths(tick: Res<'_, SimTick>, deaths: Option<Res<'_, Deaths>>) {
        let Some(deaths) = deaths else {
            return;
        };
        let ran = Tick::new(tick.start().get() - 1);
        if deaths.tick() != ran {
            return;
        }
        for death in &deaths {
            UnitDied::of(ran, &death).log();
        }
    }

    /// Logs the end of the match the tick just run ended, which reaches the clients on the match's
    /// entity.
    pub(super) fn end(ended: Query<'_, '_, &MatchEnd, Added<MatchEnd>>) {
        for &end in &ended {
            MatchEnded::of(end).log();
        }
    }
}
