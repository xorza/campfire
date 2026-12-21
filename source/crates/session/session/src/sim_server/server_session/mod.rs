use std::mem;

use bevy_app::AppExit;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::QueryState;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::Res;
use bevy_ecs::world::World;
use bevy_time::{Time, Virtual};
use campfire_common::ErrorReport;
use campfire_console::SessionPhase;
use campfire_host::MatchClock;
use campfire_host::PaceSpeed;
use campfire_host::SessionRestored;
use campfire_host::{Checkpoints, JoinError, SnapshotWriteError};
use campfire_log::LogEvent;
use campfire_net_timeline::TimelineRate;
use campfire_protocol::{Delegation, SessionTerms};
use campfire_runner::{Session, SessionWorld};
use campfire_sim::MatchRate;
use campfire_store::EXIT_WAIT;
use campfire_values::TeamSet;
use tracing::{error, info};

use crate::local_pace::frame_most;
use crate::sim_server::lobby::{Lobby, StartedLobby};
use crate::sim_server::offering::Offering;
use crate::sim_server::pending_replay::PendingReplay;
use crate::sim_server::pending_restore::PendingRestore;
use crate::sim_server::seat::{LobbySeat, Seat};
use crate::sim_server::server_session::live_match::{LiveMatch, MatchBegin, MatchSource, NewMatch};
use crate::sim_server::server_session::replay_match::ReplayMatch;

pub(crate) mod live_match;
pub(crate) mod replay_match;

/// The server's session, by its phase, each with what the phase alone holds (08-sessions.md, A
/// link's seat and the server's phase are each one enum): a system of a phase runs on its
/// condition here, and reads what its phase holds from here, so no phase leaves a part of
/// another behind. A session that ended holds its log in the world's `Session`, and runs no
/// tick and logs nothing more.
#[derive(Resource, Debug, Default)]
pub(crate) enum ServerSession {
    /// No session yet.
    #[default]
    Opening,
    /// Open for its players to join.
    Lobby(Box<Lobby>),
    /// A session a stop ended, to restore in the next frame.
    Restoring(Box<PendingRestore>),
    /// A published log, to replay in the next frame.
    ReplayWaiting(Box<PendingReplay>),
    /// Its match runs, recorded into its log.
    Live(Box<LiveMatch>),
    /// Its match replays a published log.
    Replay(Box<ReplayMatch>),
    /// Its log holds its result.
    Ended,
}

/// The joined links' seats, as a lobby that may start counts them.
pub(crate) type LobbySeats = QueryState<(Entity, &'static Seat)>;

impl ServerSession {
    /// Ends the session before the next tick, as the mode ended the match or aborted when it did
    /// not: logs the record of the checkpoint on its thread first; then the result, which the
    /// server key signs; reveals the seed; and from then on runs no tick and logs nothing, as each
    /// such system checks that the session runs. The server then publishes the log. An error when
    /// the checkpoint's snapshot was not written, or not within the exit's wait, as the log can
    /// then not be published: the session ends with no result.
    pub(crate) fn end(world: &mut World) -> Result<(), SnapshotWriteError> {
        if world.contains_resource::<Checkpoints>() {
            Checkpoints::settle(world, EXIT_WAIT)?;
            world.remove_resource::<Checkpoints>();
        }
        let result = world.session_result();
        let mut session = world.resource_mut::<Session>();
        session
            .serve_result(result)
            .expect("the server's own result holds");
        session.reveal_seed();
        *world.resource_mut::<Self>() = Self::Ended;
        Ok(())
    }

    /// The lobby is open.
    pub(crate) fn lobby(session: Res<'_, Self>) -> bool {
        matches!(*session, Self::Lobby(_))
    }

    /// A session waits to restore or to replay.
    pub(crate) fn waits(session: Res<'_, Self>) -> bool {
        matches!(*session, Self::Restoring(_) | Self::ReplayWaiting(_))
    }

    /// A live match runs, whose session has not ended.
    pub(crate) fn live(session: Res<'_, Self>) -> bool {
        matches!(*session, Self::Live(_))
    }

    /// A replay runs.
    pub(crate) fn replay(session: Res<'_, Self>) -> bool {
        matches!(*session, Self::Replay(_))
    }

    /// Whether its match started live, running or ended.
    pub(crate) const fn is_started(&self) -> bool {
        matches!(self, Self::Live(_) | Self::Ended)
    }

    /// The console's phase of it.
    pub(crate) const fn phase(&self) -> SessionPhase {
        match self {
            Self::Opening => SessionPhase::Opening,
            Self::Lobby(_) => SessionPhase::Lobby,
            Self::Restoring(_) => SessionPhase::Restoring,
            Self::Live(_) | Self::Ended => SessionPhase::Running,
            Self::ReplayWaiting(_) | Self::Replay(_) => SessionPhase::Replaying,
        }
    }

    /// What it offers each new link, in a phase that admits links.
    pub(crate) fn offering_mut(&mut self) -> Option<&mut Offering> {
        match self {
            Self::Lobby(lobby) => Some(lobby.offering_mut()),
            Self::Live(live) => Some(live.offering_mut()),
            Self::Replay(replay) => Some(replay.offering_mut()),
            Self::Opening | Self::Restoring(_) | Self::ReplayWaiting(_) | Self::Ended => None,
        }
    }

    /// The clock of its match, while one runs.
    pub(crate) fn clock(&self) -> Option<MatchClock> {
        match self {
            Self::Live(live) => Some(live.clock()),
            Self::Replay(replay) => Some(replay.clock()),
            _ => None,
        }
    }

    /// Its live match, which a system on `live` reads.
    pub(crate) fn live_mut(&mut self) -> &mut LiveMatch {
        match self {
            Self::Live(live) => live,
            _ => panic!("a live match's system runs while one runs"),
        }
    }

    /// Its replay, which a system on `replay` reads.
    pub(crate) fn replay_mut(&mut self) -> &mut ReplayMatch {
        match self {
            Self::Replay(replay) => replay,
            _ => panic!("a replay's system runs while one runs"),
        }
    }

    /// Seats the spectator of `link`, which chose to watch `teams`, with `watching` spectators
    /// in the session, while its phase admits one more.
    pub(crate) fn seat_spectator(
        &self,
        world: &mut World,
        link: Entity,
        teams: TeamSet,
        watching: usize,
    ) -> Result<(), JoinError> {
        match self {
            Self::Lobby(lobby) => lobby.seat_spectator(world, link, teams, watching),
            Self::Live(live) => live.seat_spectator(world, link, teams, watching),
            Self::Replay(replay) => replay.seat_spectator(world, link, teams, watching),
            _ => panic!("a phase that offers takes the answers"),
        }
    }

    /// Seats the player of `link`, whom `delegation` names: in the lobby, in the live match, or
    /// nowhere in a replay, whose log alone plays its player slots.
    pub(crate) fn seat_player(
        &mut self,
        world: &mut World,
        link: Entity,
        delegation: Delegation,
    ) -> Result<(), JoinError> {
        match self {
            Self::Lobby(lobby) => lobby.seat_player(world, link, delegation),
            Self::Live(live) => live.seat_player(world, link, delegation),
            Self::Replay(_) => Err(JoinError::NoPlayerSlot),
            _ => panic!("a phase that offers takes the answers"),
        }
    }

    /// Begins the match of the session that waits, a restore's or a replay's, and logs it; an
    /// error, logged, ends the app.
    pub(crate) fn open_waiting(world: &mut World) {
        match mem::take(&mut *world.resource_mut::<Self>()) {
            Self::Restoring(restore) => {
                let PendingRestore {
                    session,
                    packages,
                    server,
                    bots,
                    checked,
                } = *restore;
                let id = session.log.session_id();
                let begin = MatchBegin {
                    source: MatchSource::Restored(session),
                    packages: &packages,
                    server: &server,
                    bots,
                    checked,
                };
                match LiveMatch::begin(world, begin) {
                    Ok(()) => {
                        let tick = world.resource::<Session>().next_tick();
                        SessionRestored { session: id, tick }.log();
                    }
                    Err(error) => {
                        error!(error = %ErrorReport::of(&error), "the session's match does not restore");
                        world.write_message(AppExit::error());
                    }
                }
            }
            Self::ReplayWaiting(replay) => {
                let (id, through) = (replay.log.session_id(), replay.through);
                match ReplayMatch::begin(world, *replay) {
                    Ok(()) => {
                        info!(session = %id, tick = %through, "replayed the log through the report's tick");
                    }
                    Err(error) => {
                        error!(error = %ErrorReport::of(&error), "the log's match does not replay");
                        world.write_message(AppExit::error());
                    }
                }
            }
            _ => panic!("a session opens while one waits"),
        }
    }

    /// Starts the lobby's match once every player slot is taken and, of a watched lobby, its
    /// watcher joined: the lobby's players take the player slots in the order of their places,
    /// and its spectators watch the match.
    pub(crate) fn start_when_full(world: &mut World, seats: &mut LobbySeats) {
        let (mut players, mut watching) = (0, 0);
        for (_, seat) in seats.iter(world) {
            match seat {
                Seat::Lobby(LobbySeat::Player { .. }) => players += 1,
                Seat::Lobby(LobbySeat::Spectator(_)) => watching += 1,
                _ => {}
            }
        }
        let Self::Lobby(lobby) = world.resource::<Self>() else {
            panic!("a lobby's system runs while one is open");
        };
        if !lobby.is_full(players, watching) {
            return;
        }
        let Self::Lobby(lobby) = mem::take(&mut *world.resource_mut::<Self>()) else {
            unreachable!("the lobby just read");
        };
        let StartedLobby {
            log,
            seeds,
            files,
            clients,
            packages,
            server,
            bots,
            checked,
        } = lobby.start(seats.iter(world));
        let begin = MatchBegin {
            source: MatchSource::New(NewMatch {
                log,
                seeds,
                files,
                clients: &clients,
            }),
            packages: &packages,
            server: &server,
            bots,
            checked,
        };
        LiveMatch::begin(world, begin).expect("the lobby's terms come from its own packages");
    }
}

/// Takes the session's `terms` before its match begins: bounds the server's frames, so a frame
/// advances its clock by `SimTick::FRAME_MOST` at most, each as long as the clock's tick now,
/// which a local match's pace may have set. The match's `MatchFacts` keep their visibility, the
/// one copy of it, which each data filter takes its audience from as the match's entities spawn.
fn take_terms(world: &mut World, terms: &SessionTerms) {
    let session = MatchRate::new(terms.tick_hz).rate();
    let rate = world.resource::<TimelineRate>().0;
    assert!(
        rate <= PaceSpeed::Fastest.rate(session),
        "the server ticks at the session's rate at most at the fastest speed, not at {rate:?}"
    );
    world
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(frame_most(rate));
}
