use std::convert::Infallible;
use std::sync::Arc;

use bevy_ecs::entity::Entity;
use bevy_ecs::system::{Query, Res};
use bevy_ecs::world::World;
use bevy_time::{Fixed, Time};
use campfire_common::{ErrorReport, Ticks};
use campfire_host::JoinError;
use campfire_host::JournalCommand;
use campfire_host::JournalRefusal;
use campfire_host::JournalRefused;
use campfire_host::MatchBeginError;
use campfire_host::MatchClock;
use campfire_host::Pace;
use campfire_host::Reports;
use campfire_host::WatchStart;
use campfire_log::LogEvent;
use campfire_net_messages::MessageReceiver;
use campfire_net_timeline::LocalTimeline;
use campfire_runner::{Session, SessionSource, SessionWorld};
use campfire_values::TeamSet;
use tracing::{error, info};

use crate::sim_server::offering::Offering;
use crate::sim_server::pending_replay::PendingReplay;
use crate::sim_server::seat::Seat;
use crate::sim_server::server_session::{self, ServerSession};
use crate::sim_server::viewer::Watching;

/// A server's match that replays a published log (08-sessions.md, The client opens a report):
/// it offers the log's terms to every new link and admits one spectator, who watches the views
/// of the teams it chose, or every unit when it chose every team or none. A player finds no
/// player slot, as the log alone plays them, and the session logs nothing of either; a report
/// the spectator takes holds the log.
#[derive(Debug)]
pub(crate) struct ReplayMatch {
    offering: Offering,
    clock: MatchClock,
    /// The pace the replay holds paused at its log's end.
    pace: Arc<Pace>,
    /// The session ran its log's last tick, which the replay told once.
    ended: bool,
}

impl ReplayMatch {
    /// Begins the replay of `replay.log`: its session a verifier's, which logs and signs
    /// nothing, replays it through tick `replay.through` before the server's first frame, as a
    /// restore replays its log, and runs on from the next fixed tick to the log's end, as
    /// `Session::runs_on` stops it there. No player and no bot plays, and no journal or
    /// checkpoint is kept.
    pub(crate) fn begin(world: &mut World, replay: PendingReplay) -> Result<(), MatchBeginError> {
        let PendingReplay {
            log,
            seeds,
            through,
            packages,
            server,
            checked,
            pace,
        } = replay;
        assert!(
            through < log.next_tick(),
            "a replay runs through a tick its log ran, as a verifier runs no live tick"
        );
        let terms = log.header().terms.clone();
        server_session::take_terms(world, &terms);
        let offering = Offering::new(terms, &server);
        let source = SessionSource {
            log,
            seeds,
            packages: &packages,
            checked,
            signer: None,
        };
        Session::start(world, source).map_err(MatchBeginError::Start)?;
        world
            .replay_to(through.after(Ticks::ONE), |_| Ok::<(), Infallible>(()))
            .unwrap_or_else(|never| match never {});
        let next = world.resource::<Session>().next_tick();
        let clock = MatchClock::rebase(world.resource::<LocalTimeline>().tick(), next);
        *world.resource_mut::<ServerSession>() = ServerSession::Replay(Box::new(Self {
            offering,
            clock,
            pace,
            ended: false,
        }));
        Ok(())
    }

    pub(crate) const fn offering_mut(&mut self) -> &mut Offering {
        &mut self.offering
    }

    pub(crate) const fn clock(&self) -> MatchClock {
        self.clock
    }

    /// Seats the spectator of `link`, which chose to watch `teams`, while none of `watching`
    /// watches, and tells it the match's clock from the next tick on.
    pub(crate) fn seat_spectator(
        &self,
        world: &mut World,
        link: Entity,
        teams: TeamSet,
        watching: usize,
    ) -> Result<(), JoinError> {
        if watching > 0 {
            return Err(JoinError::NoSpectatorPlace);
        }
        let watching = if teams == TeamSet::ALL || teams == TeamSet::NONE {
            Watching::Everything
        } else {
            Watching::Teams(teams)
        };
        let next = world.resource::<Session>().next_tick();
        let start = WatchStart {
            clock: self.clock.since(next),
        };
        Seat::watch(world, link, watching, start);
        Ok(())
    }

    /// Takes the journal commands of the spectator: a report's writes the log the replay replays
    /// into the report's folder, so the report replays as the one it opens; a save or a load is
    /// refused, as a replay keeps no save. Each is logged.
    pub(crate) fn take_commands(
        mut links: Query<'_, '_, (&Seat, &mut MessageReceiver<JournalCommand>)>,
        session: Res<'_, Session>,
        reports: Option<Res<'_, Reports>>,
    ) {
        for (seat, mut receiver) in &mut links {
            if seat.watching().is_none() {
                continue;
            }
            for command in receiver.receive() {
                let (JournalCommand::Report(key), Some(reports)) = (command, reports.as_deref())
                else {
                    JournalRefused {
                        refusal: JournalRefusal::Replay,
                    }
                    .log();
                    continue;
                };
                match reports.write_replayed(key, session.log()) {
                    Ok(()) => info!(tick = %key.tick, "wrote the replayed log into the report"),
                    Err(problem) => {
                        error!(tick = %key.tick, error = %ErrorReport::of(&problem), "could not write the replayed log into the report");
                    }
                }
            }
        }
    }

    /// Holds the pace paused once the session ran the log's last tick, as there is no tick
    /// more to play, so the replay's viewer stands at the log's end as at the report's tick;
    /// logs it once. It runs in each fixed step after the sim tick, where it drops the time the
    /// frame holds for more steps, and in each frame before the pace applies, so a play at the
    /// end runs no step: a step with no sim tick moves the stack's tick alone, and the viewer,
    /// whose clock counts a sim tick for each, would stand past the log's end.
    pub(crate) fn hold(world: &mut World) {
        let session = world.resource::<Session>();
        if session.runs_on() {
            return;
        }
        let tick = session.next_tick();
        let mut fixed = world.resource_mut::<Time<Fixed>>();
        let held = fixed.overstep();
        fixed.discard_overstep(held);
        let mut server = world.resource_mut::<ServerSession>();
        let replay = server.replay_mut();
        replay.pace.set_paused(true);
        if !replay.ended {
            replay.ended = true;
            info!(%tick, "the replay ran its log's last tick");
        }
    }
}
