use std::sync::Arc;
use std::time::Duration;

use bevy_ecs::entity::Entity;
use bevy_ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy_ecs::world::{Mut, World};
use campfire_common::{ErrorReport, PlayerSlot, Tick};
use campfire_declarations::MatchFacts;
use campfire_host::BotDriver;
use campfire_host::Checkpoints;
use campfire_host::Dismissed;
use campfire_host::JoinError;
use campfire_host::LeaveMatch;
use campfire_host::MatchBeginError;
use campfire_host::MatchClock;
use campfire_host::MatchLoaded;
use campfire_host::SaveLoaded;
use campfire_host::ServerBots;
use campfire_host::ServerSetup;
use campfire_host::WatchStart;
use campfire_host::{ChainHead, Fault, LogFilled, MatchStart, PlayerSlotChain, WorkerFaults};
use campfire_host::{JournalFrom, JournalWatch};
use campfire_host::{ReplayWith, Replayed, RestoredSession, SessionFiles};
use campfire_log::LogEvent;
use campfire_mode::ModeWorld;
use campfire_net_connection::Disconnect;
use campfire_net_messages::{MessageReceiver, MessageSender};
use campfire_net_timeline::{Clock, LocalTimeline};
use campfire_package::ModePackages;
use campfire_protocol::{
    Controller, Delegation, LeaveReason, ServerInput, ServerInputError, ServerSeeds, SessionLog,
    SessionTerms, SignedReceipt,
};
use campfire_runner::{
    CheckedTerms, PlayerSlotFor, ServerInputRefusal, Session, SessionSource, SessionWorld,
};
use campfire_values::TeamSet;
use tracing::info;

use crate::close_code::CloseCode;
use crate::net_protocol::MatchChannel;
use crate::sim_server::offering::Offering;
use crate::sim_server::receipts::Receipts;
use crate::sim_server::seat::{LobbySeat, Seat};
use crate::sim_server::server_session::{self, ServerSession};
use crate::sim_server::spectators::Spectators;

/// A server's match that runs live, recorded into its log, from its begin to its session's end:
/// what it offers each new link, when each player slot's player was found gone, its clock, and
/// the receipts it gave. Who plays a player slot is the seat of that player's link, the one
/// record of it (08-sessions.md, A player slot's link has one record).
///
/// A player whose link fails keeps their player slot for the grace period, and leaves it after,
/// or at once when they ask. A main key that controls a player slot gets it back, its live link
/// ended if it has one, as the newest login wins; one that left a player slot still reserved,
/// played by a bot or open gets it back too; any other gets an open player slot when the mode
/// lets a player join late, else a bot's when it lets a player take a bot's over, else a refusal.
#[derive(Debug)]
pub(crate) struct LiveMatch {
    offering: Offering,
    /// By player slot: when the server found the player slot's player with no link, from which
    /// their grace period runs, by the server's real clock; none of a player slot whose player
    /// holds a link, or that no player controls.
    gone: Vec<Option<Duration>>,
    clock: MatchClock,
    /// The next tick as the frame's fixed ticks started.
    frame_start: Tick,
    receipts: Receipts,
}

/// Where a server's match begins from.
#[derive(Debug)]
pub(crate) enum MatchSource<'a> {
    /// A new session, its lobby full.
    New(NewMatch<'a>),
    /// A session a stop ended, a crash or a failed journal, of which the server keeps the files.
    Restored(RestoredSession),
}

/// A new session's match: the log of its header, the seeds of its segments, its journal and
/// snapshots' directory if the server keeps them, and the links of its players, each with its
/// player slot.
#[derive(Debug)]
pub(crate) struct NewMatch<'a> {
    pub(crate) log: SessionLog,
    pub(crate) seeds: ServerSeeds,
    pub(crate) files: Option<SessionFiles>,
    pub(crate) clients: &'a [(PlayerSlot, Entity)],
}

/// What `LiveMatch::begin` takes: the source, the packages of its mode, the server's setup,
/// the server's bots, and the session's terms as the mode's rules checked them.
#[derive(Debug)]
pub(crate) struct MatchBegin<'a> {
    pub(crate) source: MatchSource<'a>,
    pub(crate) packages: &'a ModePackages,
    pub(crate) server: &'a ServerSetup,
    pub(crate) bots: ServerBots,
    pub(crate) checked: CheckedTerms,
}

impl MatchSource<'_> {
    const fn terms(&self) -> &SessionTerms {
        match self {
            Self::New(new) => &new.log.header().terms,
            Self::Restored(restored) => restored.terms(),
        }
    }
}

impl LiveMatch {
    /// Begins the match of `begin.source` in the next fixed tick, recording into its log, each
    /// segment drawing from its seed, and runs it from then on. A frame advances the server's
    /// clock by `SimTick::FRAME_MOST` at most; a longer frame's time past that is dropped, and
    /// logged. Every unit replicates to the clients whose team sees it, and the owner's client
    /// predicts it, but a projectile or an area. With its files, the log goes into the journal
    /// as the server logs it, `JournalWatch` watches it, and the server takes the checkpoints
    /// due. The server's bots play their player slots.
    ///
    /// A new match starts at tick 0: each of its players' links takes its player slot, and each
    /// of the lobby's spectators watches. A restored match builds from the snapshot of the latest
    /// checkpoint whose record the log holds, or from tick 0 with none, and replays its log to
    /// the tick the server stopped before, keeping each tick's state hash while the world holds
    /// `TickHashes`; a checkpoint begun with no record is taken again as the replay reaches its
    /// boundary, and one due at the last boundary, as a save the mode asked for, begins there.
    /// Each player slot a player controls is gone from then, so the ticks the stop lost take no
    /// time in the sim, and the players come back by a join.
    pub(crate) fn begin(world: &mut World, begin: MatchBegin<'_>) -> Result<(), MatchBeginError> {
        let MatchBegin {
            source,
            packages,
            server,
            bots,
            checked,
        } = begin;
        let terms = source.terms().clone();
        server_session::take_terms(world, &terms);
        let offering = Offering::new(terms, server);
        let signer = Arc::clone(&server.signer);
        let (files, clients) = match source {
            MatchSource::New(new) => {
                let NewMatch {
                    log,
                    seeds,
                    files,
                    clients,
                } = new;
                assert_eq!(
                    clients.len(),
                    log.header().players().count(),
                    "one client per player"
                );
                let source = SessionSource {
                    log,
                    seeds,
                    packages,
                    checked,
                    signer: Some(signer),
                };
                Session::start(world, source).map_err(MatchBeginError::Start)?;
                let files = files.map(|SessionFiles { journal, snapshots }| {
                    let mut session = world.resource_mut::<Session>();
                    let watch = JournalWatch::keep(&mut session, journal, JournalFrom::Start);
                    (watch, snapshots)
                });
                (files, Some(clients))
            }
            MatchSource::Restored(restored) => {
                let with = ReplayWith {
                    packages,
                    signer,
                    checked,
                };
                let Replayed { journal, snapshots } =
                    restored.replay(world, with, Self::replayed)?;
                (Some((journal, snapshots)), None)
            }
        };
        if let Some((journal, snapshots)) = files {
            world.insert_resource(journal);
            Checkpoints::start(world, snapshots);
        }
        let log = world.resource::<Session>().log();
        let (player_slots, next) = (log.player_slot_count(), log.next_tick());
        let clock = MatchClock::rebase(world.resource::<LocalTimeline>().tick(), next);
        let driver = BotDriver::new(bots, next, world);
        world.insert_resource(driver);
        let live = Self {
            offering,
            gone: vec![None; usize::try_from(player_slots).expect("player slots fit usize")],
            clock,
            frame_start: next,
            receipts: Receipts::new(player_slots),
        };
        if let Some(clients) = clients {
            for &(player_slot, link) in clients {
                let chain = PlayerSlotChain::new_of(world.resource::<Session>().log(), player_slot);
                live.play(world, link, player_slot, chain);
            }
            let mut seats = world.query::<(Entity, &Seat)>();
            let spectators: Vec<_> = seats
                .iter(world)
                .filter_map(|(link, seat)| match seat {
                    Seat::Lobby(LobbySeat::Spectator(watching)) => Some((link, *watching)),
                    _ => None,
                })
                .collect();
            for (link, watching) in spectators {
                Seat::watch(world, link, watching, live.watch_start(world));
            }
            *world.resource_mut::<ServerSession>() = ServerSession::Live(Box::new(live));
        } else {
            *world.resource_mut::<ServerSession>() = ServerSession::Live(Box::new(live));
            // The stop may have come after the tick before this boundary, before the save it
            // made due here began. The session may end there, and then logs nothing more.
            Self::at_boundary(world);
            let now = world.resource::<Clock>().now().elapsed();
            world.resource_scope(|world, mut server: Mut<'_, ServerSession>| {
                if let ServerSession::Live(live) = &mut *server {
                    live.gone_from_now(&mut world.resource_mut::<Session>(), now);
                }
            });
        }
        Ok(())
    }

    pub(crate) const fn offering_mut(&mut self) -> &mut Offering {
        &mut self.offering
    }

    pub(crate) const fn clock(&self) -> MatchClock {
        self.clock
    }

    /// The next tick as the frame's fixed ticks started.
    pub(crate) const fn frame_start(&self) -> Tick {
        self.frame_start
    }

    /// Starts a frame's fixed ticks at `next`, the session's next tick.
    pub(crate) const fn start_frame(&mut self, next: Tick) {
        self.frame_start = next;
    }

    /// Seats the spectator of `link`, which chose to watch `teams`, with `watching` spectators in
    /// the match, while a place is free, and tells it the match's clock from the next tick on.
    pub(crate) fn seat_spectator(
        &self,
        world: &mut World,
        link: Entity,
        teams: TeamSet,
        watching: usize,
    ) -> Result<(), JoinError> {
        let visibility = &world.resource::<MatchFacts>().visibility;
        let watching = Spectators::place(visibility, watching, teams)?;
        Seat::watch(world, link, watching, self.watch_start(world));
        Ok(())
    }

    /// Seats the player of `link`, whom `delegation` names, in their player slot, and logs what
    /// that changes: the player slot their main key holds, its older link dismissed, or the one
    /// they join.
    pub(crate) fn seat_player(
        &mut self,
        world: &mut World,
        link: Entity,
        delegation: Delegation,
    ) -> Result<(), JoinError> {
        let mut session = world.resource_mut::<Session>();
        let (player_slot, chain) = match session.player_slot_for(&delegation) {
            Some(PlayerSlotFor::Held {
                player_slot,
                chain,
                renews,
            }) => {
                if renews {
                    let renewal = ServerInput::Renew {
                        player_slot,
                        delegation,
                    };
                    Self::serve(&mut session, renewal)?;
                }
                if self.gone[player_slot.index()].is_some() {
                    Self::serve(&mut session, ServerInput::Connected { player_slot })?;
                    self.gone[player_slot.index()] = None;
                }
                let head = ChainHead {
                    next_seq: chain.next_seq(),
                    head: chain.head(),
                    last_stamp: session.log().last_stamp(player_slot),
                };
                (player_slot, PlayerSlotChain::Held(head))
            }
            Some(PlayerSlotFor::Join(player_slot)) => {
                let join = ServerInput::Join {
                    player_slot,
                    delegation,
                };
                Self::serve(&mut session, join)?;
                let chain = PlayerSlotChain::new_of(session.log(), player_slot);
                (player_slot, chain)
            }
            None => return Err(JoinError::NoPlayerSlot),
        };
        let mut seats = world.query::<(Entity, &Seat)>();
        let older = seats
            .iter(world)
            .find(|(_, seat)| seat.player_slot() == Some(player_slot))
            .map(|(older, _)| older);
        if let Some(older) = older {
            info!(
                player_slot = player_slot.get(),
                ?older,
                "a newer login took the player's player slot"
            );
            Seat::dismiss(world, older, Dismissed::Superseded);
        }
        self.play(world, link, player_slot, chain);
        Ok(())
    }

    /// Watches the player slots, in their order: a player who asks to leave logs `Leave` at
    /// once, and their link ends; a player slot whose player holds no link logs `Disconnected`,
    /// and the grace period runs from then by the server's real clock; one whose player is still
    /// gone after it logs the player's `Leave` after grace.
    pub(crate) fn watch(
        clock: Res<'_, Clock>,
        mut server: ResMut<'_, ServerSession>,
        mut session: ResMut<'_, Session>,
        seats: Query<'_, '_, (Entity, &Seat)>,
        mut leaves: Query<'_, '_, &mut MessageReceiver<LeaveMatch>>,
        mut holders: Local<'_, Vec<Option<Entity>>>,
        mut commands: Commands<'_, '_>,
    ) {
        let live = server.live_mut();
        let now = clock.now().elapsed();
        let grace = live.offering.times().grace();
        holders.clear();
        holders.resize(live.gone.len(), None);
        for (link, seat) in &seats {
            if let Some(player_slot) = seat.player_slot() {
                holders[player_slot.index()] = Some(link);
            }
        }
        let player_slots = (0..).map(PlayerSlot::new);
        for (player_slot, (&holder, gone)) in player_slots.zip(holders.iter().zip(&mut live.gone)) {
            if let Some(link) = holder {
                debug_assert_eq!(*gone, None, "a player who holds a link is not gone");
                // A link holds a message's receiver from the first one it receives.
                if let Ok(mut receiver) = leaves.get_mut(link)
                    && receiver.receive().count() > 0
                {
                    Self::leave(&mut session, player_slot, LeaveReason::Asked);
                    commands.trigger(Disconnect {
                        entity: link,
                        reason: CloseCode::Left.app(),
                    });
                }
                continue;
            }
            let played = matches!(
                session.log().controller(player_slot),
                Some(Controller::Player { .. })
            );
            match *gone {
                _ if !played => *gone = None,
                None => {
                    info!(
                        player_slot = player_slot.get(),
                        "a player's link failed; their grace period runs"
                    );
                    Self::serve_unless_full(
                        &mut session,
                        ServerInput::Disconnected { player_slot },
                    );
                    *gone = Some(now);
                }
                Some(since) if now.saturating_sub(since) >= grace => {
                    info!(
                        player_slot = player_slot.get(),
                        "a player's grace period passed"
                    );
                    Self::leave(&mut session, player_slot, LeaveReason::Grace);
                    *gone = None;
                }
                Some(_) => {}
            }
        }
    }

    /// Gives each seated player whose durable head moved a receipt of it, once a second.
    pub(crate) fn give_receipts(
        clock: Res<'_, Clock>,
        mut server: ResMut<'_, ServerSession>,
        mut session: ResMut<'_, Session>,
        journal: Option<Res<'_, JournalWatch>>,
        mut links: Query<'_, '_, (&Seat, &mut MessageSender<SignedReceipt>)>,
    ) {
        let receipts = &mut server.live_mut().receipts;
        if receipts.is_due(clock.now().elapsed())
            && let Some(journal) = journal
        {
            receipts.give(&mut session, &journal, &mut links);
        }
    }

    /// Runs the match on from the save its session went back to in place (08-sessions.md, A load
    /// goes back in place): the match's clock and the frame start from the save's tick, the bots
    /// play again from it, and no player holds a receipt of the inputs the load dropped. Every
    /// joined link learns of the load and holds no seat more, so it takes no input, and the next
    /// offer goes to it as to a link that connects. Each player slot a player controls is gone
    /// from then, as after a restore, until its player joins again.
    pub(crate) fn follow_load(world: &mut World) {
        let log = world.resource::<Session>().log();
        let (id, player_slots, next) = (log.session_id(), log.player_slot_count(), log.next_tick());
        BotDriver::load(world, next);
        let mut seated = world.query::<(Entity, &Seat, &mut MessageSender<MatchLoaded>)>();
        let joined: Vec<Entity> = seated
            .iter_mut(world)
            .filter(|(_, seat, _)| matches!(seat, Seat::Player { .. } | Seat::Spectator(_)))
            .map(|(link, _, mut sender)| {
                sender.send::<MatchChannel>(MatchLoaded { tick: next });
                link
            })
            .collect();
        for link in joined {
            world.entity_mut(link).remove::<Seat>();
        }
        let clock = MatchClock::rebase(world.resource::<LocalTimeline>().tick(), next);
        let now = world.resource::<Clock>().now().elapsed();
        world.resource_scope(|world, mut server: Mut<'_, ServerSession>| {
            let live = server.live_mut();
            live.clock = clock;
            live.frame_start = next;
            live.receipts = Receipts::new(player_slots);
            live.gone_from_now(&mut world.resource_mut::<Session>(), now);
        });
        SaveLoaded {
            session: id,
            tick: next,
        }
        .log();
    }

    /// Whether every player slot a player controlled has left, so no player holds a link either:
    /// the session of `world` then ends.
    pub(crate) fn is_empty(world: &World) -> bool {
        let log = world.resource::<Session>().log();
        log.played_player_slots().next().is_none()
    }

    /// Finds each player slot a player controls gone from `now`, the server's real time, and
    /// logs it `Disconnected` into `session`: the players of a match that restored, or went back
    /// to a save, come back by a join.
    fn gone_from_now(&mut self, session: &mut Session, now: Duration) {
        for (player_slot, gone) in (0..).map(PlayerSlot::new).zip(&mut self.gone) {
            let played = matches!(
                session.log().controller(player_slot),
                Some(Controller::Player { .. })
            );
            *gone = played.then_some(now);
            if played {
                Self::serve_unless_full(session, ServerInput::Disconnected { player_slot });
            }
        }
    }

    /// Seats `link` as the player of `player_slot`, who signs `chain`, and tells its client the
    /// match's start from the next tick on.
    fn play(
        &self,
        world: &mut World,
        link: Entity,
        player_slot: PlayerSlot,
        chain: PlayerSlotChain,
    ) {
        let team = world
            .team_of(player_slot)
            .expect("every player slot has a team");
        let log = world.resource::<Session>().log();
        let start = MatchStart {
            clock: self.clock.since(log.next_tick()),
            player_slot,
            team,
            chain,
            loaded: log.is_loaded(),
        };
        Seat::play(world, link, start);
    }

    /// The match's clock from the next tick of `world`'s session on, as a spectator is told it.
    fn watch_start(&self, world: &World) -> WatchStart {
        WatchStart {
            clock: self.clock.since(world.resource::<Session>().next_tick()),
        }
    }

    /// Logs the leave of `player_slot`'s player for `reason`, the player slot becoming what the
    /// mode says.
    fn leave(session: &mut Session, player_slot: PlayerSlot, reason: LeaveReason) {
        let becomes = session.after_leave();
        info!(
            player_slot = player_slot.get(),
            ?reason,
            ?becomes,
            "a player left"
        );
        Self::serve_unless_full(
            session,
            ServerInput::Leave {
                player_slot,
                reason,
                becomes,
            },
        );
    }

    /// Logs `input` into `session`, which signs it.
    fn serve(session: &mut Session, input: ServerInput<'_>) -> Result<(), JoinError> {
        session.serve(input).map_err(JoinError::Refused)
    }

    /// Logs `input`, a change of a link or a leave, which its player slot's player always allows,
    /// into `session`, which signs it; none when the log is full, as the session then ends at
    /// the next boundary, before the tick it would apply in.
    fn serve_unless_full(session: &mut Session, input: ServerInput<'_>) {
        match Self::serve(session, input) {
            Ok(())
            | Err(JoinError::Refused(ServerInputRefusal::Log(ServerInputError::LogFull))) => {}
            Err(error) => panic!("the server's own input holds: {}", ErrorReport::of(&error)),
        }
    }

    /// At the boundary before the next tick: ends the session when its log is full, which the
    /// room the log keeps lets it do; else begins the checkpoint due there, as
    /// `Checkpoints::begin` does when the session keeps them, and ends the session when that
    /// gives that it ends there. A checkpoint still on its thread that is not written then is a
    /// fault, as the log can not be published.
    pub(in crate::sim_server) fn at_boundary(world: &mut World) {
        let session = world.session();
        let ends = if session.is_log_full() {
            LogFilled {
                tick: session.log().next_tick(),
            }
            .log();
            true
        } else {
            world.contains_resource::<Checkpoints>() && Checkpoints::begin(world)
        };
        if ends && let Err(error) = ServerSession::end(world) {
            world
                .resource_mut::<WorkerFaults>()
                .report(Fault::Snapshot(error));
        }
    }

    /// What a replayed tick of a restore leaves: a test's hash of it, which a test's build keeps.
    #[cfg_attr(
        not(feature = "internals"),
        expect(
            clippy::missing_const_for_fn,
            reason = "a test's build keeps the tick's hash, which no const fn computes"
        )
    )]
    fn replayed(
        #[cfg_attr(
            not(feature = "internals"),
            expect(unused_variables, reason = "only a test's build keeps a tick's hash")
        )]
        world: &mut World,
    ) {
        #[cfg(feature = "internals")]
        #[expect(
            clippy::absolute_paths,
            reason = "a gated statement names its item in full, with no gated import"
        )]
        campfire_host::internals::TickHashes::record(world);
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::sim_server::server_session::live_match::LiveMatch;

    impl LiveMatch {
        /// Makes the next round of receipts go out in the server's next update.
        pub(crate) const fn give_receipts_now(&mut self) {
            self.receipts.due_now();
        }

        /// Holds the next round of receipts until `give_receipts_now`.
        pub(crate) const fn hold_receipts(&mut self) {
            self.receipts.hold();
        }
    }
}
