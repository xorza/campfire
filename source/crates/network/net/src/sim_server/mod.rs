use bevy_app::{
    App, First, FixedUpdate, Last, Plugin, PostUpdate, RunFixedMainLoop, RunFixedMainLoopSystems,
    Update,
};
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Added, QueryState};
use bevy_ecs::schedule::common_conditions::{not, resource_exists};
use bevy_ecs::schedule::{IntoScheduleConfigs, SystemSet};
use bevy_ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy_ecs::world::World;
use bevy_time::{Real, Time, Virtual};
use campfire_common::ErrorReport;
use campfire_common::{PlayerSlot, Tick};
use campfire_declarations::CapabilitySet;
use campfire_host::BotDriver;
use campfire_host::Checkpoints;
use campfire_host::ConsoleStdio;
use campfire_host::Fault;
use campfire_host::Hosting;
use campfire_host::InputLogged;
use campfire_host::InputMessage;
use campfire_host::InputMessageRefused;
use campfire_host::InputMessageUnfit;
use campfire_host::InputNeverApplied;
use campfire_host::JournalCommand;
use campfire_host::JournalCommands;
use campfire_host::JournalRefused;
use campfire_host::JournalTaken;
use campfire_host::JournalWatch;
use campfire_host::LogFilled;
use campfire_host::MatchConsole;
use campfire_host::MatchEnded;
use campfire_host::Reports;
use campfire_host::ServerFrame;
use campfire_host::SessionDir;
use campfire_host::TicksCaughtUp;
use campfire_host::TimeDropped;
use campfire_host::UnitDied;
use campfire_host::WorkerFaults;
use campfire_log::LogEvent;
use campfire_math::TickRate;
use campfire_mode::MatchEnd;
use campfire_net_connection::Disconnect;
use campfire_net_link::{LinkOf, LinkSystems};
use campfire_net_messages::MessageReceiver;
use campfire_net_replication::{ReplicationSender, RoomAllocator, RoomPlugin};
use campfire_net_stack::ServerPlugins;
use campfire_net_timeline::LocalTimeline;
use campfire_protocol::{Applied, Controller, InputError, PlayerPacket};
use campfire_runner::{Session, SessionWorld};
use campfire_sim::SimTick;
use campfire_units::Deaths;
use tracing::trace_span;

use crate::close_code::CloseCode;
use crate::local_pace::PaceSystems;
use crate::net_protocol::NetProtocolPlugin;
use crate::sim_server::ack_sender::AckSender;
use crate::sim_server::data_filter::DataFilters;
use crate::sim_server::door::Door;
use crate::sim_server::kind_shows::{KindShows, ShowSystems};
use crate::sim_server::seat::Seat;
use crate::sim_server::server_console::ServerConsole;
use crate::sim_server::server_session::ServerSession;
use crate::sim_server::server_session::live_match::LiveMatch;
use crate::sim_server::server_session::replay_match::ReplayMatch;
use crate::sim_server::sim_server_world::SimServerWorld;
use crate::sim_server::spectators::Spectators;
use crate::sim_server::team_rooms::TeamRooms;

pub(crate) mod ack_sender;
pub(crate) mod data_filter;
pub(crate) mod door;
pub(crate) mod kind_shows;
pub(crate) mod lobby;
pub(crate) mod offering;
pub(crate) mod pending_replay;
pub(crate) mod pending_restore;
pub(crate) mod receipts;
pub(crate) mod seat;
pub(crate) mod server_app_setup;
pub(crate) mod server_console;
pub(crate) mod server_session;
pub(crate) mod sim_server_plugins;
pub(crate) mod sim_server_world;
pub(crate) mod spectators;
pub(crate) mod team_rooms;
pub(crate) mod viewer;

/// Runs a session on a network stack server, as its `ServerSession` stands: while its lobby is
/// open, lets players join, or begins the match of the one that waits; then records the packets
/// players send, runs one sim tick in each fixed tick, and sends each client the units its team
/// sees. It hashes the state after a tick only
/// while the world holds `TickHashes`. It adds the network stack's server at its `tick_rate`, the
/// protocol, and the replication to each new link; `SimServerPlugins` adds it.
#[derive(Debug)]
pub(crate) struct SimServerPlugin {
    pub(crate) tick_rate: TickRate,
    /// The mode's declared capabilities, whose components alone replicate.
    pub(crate) capabilities: CapabilitySet,
    pub(crate) hosting: Hosting,
}

impl Plugin for SimServerPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ServerPlugins {
            tick_rate: self.tick_rate,
        });
        app.add_plugins((
            NetProtocolPlugin {
                capabilities: self.capabilities,
            },
            RoomPlugin,
        ));
        DataFilters::register(app, self.capabilities);
        KindShows::register(app);
        let rooms = TeamRooms::new(&mut app.world_mut().resource_mut::<RoomAllocator>());
        app.insert_resource(rooms);
        app.insert_resource(self.hosting);
        app.register_required_components_with::<LinkOf, ReplicationSender>(|| ReplicationSender);
        app.init_resource::<WorkerFaults>();
        app.init_resource::<ServerSession>();
        app.configure_sets(
            Update,
            (
                ServerFrameSystems::Intake,
                ServerFrameSystems::Door,
                ServerFrameSystems::SessionUpkeep,
                ServerFrameSystems::Receipts,
                ServerFrameSystems::Saves,
                ServerFrameSystems::Console,
            )
                .chain(),
        );
        app.add_systems(
            Update,
            (
                ServerSession::open_waiting.run_if(ServerSession::waits),
                Spectators::choose_teams,
                Seat::take_leaves,
            )
                .chain()
                .in_set(ServerFrameSystems::Intake),
        );
        // A system of a live match logs, and runs on `ServerSession::live`, which another system
        // of the frame may end.
        app.add_systems(
            Update,
            (
                Door::offer_links,
                Door::take_joins,
                ServerSession::start_when_full.run_if(ServerSession::lobby),
                LiveMatch::watch.run_if(ServerSession::live),
                ReplayMatch::take_commands.run_if(ServerSession::replay),
            )
                .chain()
                .in_set(ServerFrameSystems::Door),
        );
        app.add_systems(
            Update,
            (
                Checkpoints::end.run_if(resource_exists::<Checkpoints>),
                JournalWatch::warn_slow.run_if(resource_exists::<JournalWatch>),
            )
                .chain()
                .in_set(ServerFrameSystems::SessionUpkeep),
        );
        app.add_systems(
            Update,
            LiveMatch::give_receipts
                .run_if(ServerSession::live)
                .in_set(ServerFrameSystems::Receipts),
        );
        app.add_systems(
            Update,
            Self::take_save_commands
                .run_if(ServerSession::live)
                .in_set(ServerFrameSystems::Saves),
        );
        // The console answers between the ticks, after the frame's own steps, and holds a run's
        // end after each tick and as each frame starts its time (08-sessions.md, A console's local
        // match starts paused).
        app.add_systems(
            Update,
            (
                ServerConsole::take_stdio.run_if(resource_exists::<ConsoleStdio>),
                ServerConsole::take_links.run_if(ServerConsole::is_local),
                ServerConsole::answer,
                MatchConsole::hold,
                ServerConsole::send_stdio.run_if(resource_exists::<ConsoleStdio>),
                ServerConsole::send_links.run_if(ServerConsole::is_local),
            )
                .chain()
                .distributive_run_if(resource_exists::<MatchConsole>)
                .in_set(ServerFrameSystems::Console),
        );
        app.add_systems(
            Update,
            ServerConsole::refuse_links
                .run_if(not(ServerConsole::is_local))
                .before(ServerConsole::take_stdio)
                .in_set(ServerFrameSystems::Console),
        );
        app.add_systems(
            Last,
            SessionDir::publish_reports
                .after(JournalWatch::flush)
                .run_if(resource_exists::<Reports>),
        );
        Seat::follow(app);
        app.add_systems(Last, JournalWatch::flush.run_if(resource_exists::<Session>));
        app.add_systems(
            PostUpdate,
            (Seat::end_dismissed, Seat::close_silent).after(LinkSystems::Send),
        );
        // The network stack keeps a received message for one frame only, and a frame runs no fixed
        // tick or several, so the inputs are logged in every frame, before its fixed ticks; a frame
        // that runs several is logged, as an input that missed its start waits for all of them.
        app.add_systems(
            RunFixedMainLoop,
            (
                record_inputs.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
                report_catch_up.in_set(RunFixedMainLoopSystems::AfterFixedMainLoop),
                report_dropped_time.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
            )
                .distributive_run_if(ServerSession::live),
        );
        app.add_systems(
            FixedUpdate,
            (
                BotDriver::drive.run_if(resource_exists::<BotDriver>),
                run_sim_tick,
                // Right after the tick, before any entry of the next.
                Self::at_boundary.run_if(ServerSession::live),
                report_deaths,
                report_end,
                MatchConsole::hold.run_if(resource_exists::<MatchConsole>),
            )
                .chain()
                .in_set(SimTickSystems),
        );
        #[cfg(feature = "internals")]
        #[expect(
            clippy::absolute_paths,
            reason = "a gated statement names its item in full, with no gated import"
        )]
        app.add_systems(
            FixedUpdate,
            campfire_host::internals::TickHashes::record
                .after(run_sim_tick)
                .before(Self::at_boundary)
                .in_set(SimTickSystems),
        );
        app.configure_sets(FixedUpdate, SimTickSystems.run_if(sim_tick_due));
        app.add_systems(
            FixedUpdate,
            ReplayMatch::hold
                .after(SimTickSystems)
                .run_if(ServerSession::replay),
        );
        app.add_systems(
            First,
            ReplayMatch::hold
                .before(PaceSystems)
                .run_if(ServerSession::replay),
        );
        app.configure_sets(
            FixedUpdate,
            ShowSystems
                .in_set(SimTickSystems)
                .after(Self::at_boundary)
                .before(report_deaths),
        );
    }
}

/// The steps of the server's frame in `Update`, in their order, after the network stack's: what
/// comes in from outside the session, a session waiting, a spectator's choice or a link's leave;
/// the door, which seats players and spectators, and what follows a seat; the session's upkeep,
/// its checkpoints and journal; the receipts of what the journal made durable; the players'
/// journal commands, as a load ends the run; and the console, last, which reads the frame's
/// world as it ends. An app's own system of `Update` goes after them.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ServerFrameSystems {
    Intake,
    Door,
    SessionUpkeep,
    Receipts,
    Saves,
    Console,
}

/// The systems of a fixed tick that runs a sim tick, whose condition is checked once, before the
/// first of them, so the tick runs whole even when it ends the session.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct SimTickSystems;

/// The journal commands' links, each with its seat.
type SaveLinks = QueryState<(&'static Seat, &'static mut MessageReceiver<JournalCommand>)>;

impl SimServerPlugin {
    /// At the boundary before the next tick: ends the session when its log is full, which the
    /// room the log keeps lets it do; else begins the checkpoint due there, as
    /// `Checkpoints::begin` does when the session keeps them, and ends the session when that
    /// gives that it ends there. A checkpoint still on its thread that is not written then is a
    /// fault, as the log can not be published.
    fn at_boundary(world: &mut World) {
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
        if ends && let Err(error) = world.end_session() {
            world
                .resource_mut::<WorkerFaults>()
                .report(Fault::Snapshot(error));
        }
    }

    /// Takes the journal commands of the seated players, as `JournalCommands::take` does, and runs
    /// the match on from the save a load went back to, as `LiveMatch::follow_load` does; each
    /// refused one is logged. A load ends the run the commands after it were given in, so the frame
    /// takes none of them.
    fn take_save_commands(
        world: &mut World,
        (mut links, mut taken): (Local<'_, SaveLinks>, Local<'_, Vec<JournalCommand>>),
    ) {
        for (seat, mut receiver) in links.iter_mut(world) {
            if seat.player_slot().is_some() {
                taken.extend(receiver.receive());
            }
        }
        for command in taken.drain(..) {
            match JournalCommands::take(world, command) {
                Ok(JournalTaken::Planned | JournalTaken::Failed) => {}
                Ok(JournalTaken::Loaded) => {
                    LiveMatch::follow_load(world);
                    break;
                }
                Err(refusal) => JournalRefused { refusal }.log(),
            }
        }
    }
}

/// Logs each packet received in this frame, before the next tick runs, and tells its player where
/// each of its inputs takes effect. A refused packet ends its link, which holds its seat no more
/// once it ends: a client that follows the rules sends none, and its chain no longer matches the
/// log's. The links go in the order of their player slots, as the log's order of one frame's
/// inputs must not follow the query's.
fn record_inputs(
    mut commands: Commands<'_, '_>,
    mut links: Query<'_, '_, (Entity, &Seat, &mut MessageReceiver<InputMessage>)>,
    mut acks: AckSender<'_, '_>,
    (mut session, mut server): (ResMut<'_, Session>, ResMut<'_, ServerSession>),
    mut applied: Local<'_, Vec<Applied>>,
    mut order: Local<'_, Vec<(PlayerSlot, Entity)>>,
) {
    let tick = session.log().next_tick();
    server.live_mut().start_frame(tick);
    ServerFrame { tick }.log();
    order.extend(
        links
            .iter()
            .filter_map(|(entity, seat, _)| Some((seat.player_slot()?, entity))),
    );
    order.sort_unstable();
    for (player_slot, entity) in order.drain(..) {
        let (.., mut receiver) = links.get_mut(entity).expect("a link the query just gave");
        let mut refused = false;
        for message in receiver.receive() {
            if refused {
                continue;
            }
            let next_tick = session.log().next_tick();
            let Some(inputs) = message.inputs() else {
                InputMessageUnfit { player_slot }.log();
                refused = true;
                continue;
            };
            let packet = PlayerPacket {
                player_slot,
                inputs: inputs.clone(),
                signature: message.signature(),
            };
            if let Err(error) = session.record(packet, &mut applied) {
                InputMessageRefused {
                    player_slot,
                    next_tick,
                    error: ErrorReport::of(&error).to_string(),
                }
                .log();
                // A full log is not the client's doing: the session ends at the next boundary.
                refused = error != InputError::LogFull;
                continue;
            }
            let Some(Controller::Player { chain, .. }) = session.log().controller(player_slot)
            else {
                unreachable!("a packet the log took is of a player slot a player controls");
            };
            let first_seq = chain
                .next_seq()
                .back(u64::try_from(applied.len()).expect("a count fits"))
                .expect("the chain holds the packet's inputs");
            acks.send(entity, first_seq, &applied);
            for (((stamp, _), &outcome), after) in inputs.zip(applied.iter()).zip(0..) {
                match outcome {
                    Applied::At(tick) => InputLogged {
                        player_slot,
                        seq: first_seq.plus(after),
                        stamp,
                        tick,
                    }
                    .log(),
                    Applied::Early => InputNeverApplied {
                        player_slot,
                        stamp,
                        next_tick,
                    }
                    .log(),
                }
            }
        }
        if refused {
            commands.trigger(Disconnect {
                entity,
                reason: CloseCode::InputRefused.app(),
            });
        }
    }
}

/// Logs the ticks of a frame that ran more than one, from the next tick as it started.
fn report_catch_up(session: Res<'_, Session>, server: Res<'_, ServerSession>) {
    let ServerSession::Live(live) = &*server else {
        panic!("a live match's system runs while one runs");
    };
    if let Some(caught_up) = TicksCaughtUp::of(live.frame_start(), session.log().next_tick()) {
        caught_up.log();
    }
}

/// Logs the time this frame dropped past the most a frame may advance.
fn report_dropped_time(real: Res<'_, Time<Real>>, virtual_time: Res<'_, Time<Virtual>>) {
    if let Some(dropped) = TimeDropped::of(real.delta(), virtual_time.max_delta()) {
        dropped.log();
    }
}

/// The match's clock has reached its first tick, and its session runs on, as a replay's does to
/// its log's end, so this fixed tick runs a sim tick; a session that ended holds no clock. A
/// condition's parameters are checked in every phase, so one without a match reads no session.
fn sim_tick_due(
    timeline: Res<'_, LocalTimeline>,
    server: Res<'_, ServerSession>,
    session: Option<Res<'_, Session>>,
) -> bool {
    server
        .clock()
        .is_some_and(|clock| clock.sim_tick(timeline.tick()).is_some())
        && session.is_some_and(|session| session.runs_on())
}

/// Runs the sim tick the match's clock gives this fixed tick, the session's next: the clock is
/// what the clients were told, so the server runs by it too.
fn run_sim_tick(world: &mut World) {
    let tick = world.resource::<LocalTimeline>().tick();
    let clock = world.resource::<ServerSession>().clock();
    let sim_tick = clock
        .and_then(|clock| clock.sim_tick(tick))
        .expect("a sim tick is due");
    assert_eq!(
        sim_tick,
        world.resource::<Session>().next_tick(),
        "the server runs every sim tick once, in order"
    );
    *world.resource_mut::<SimTick>() = SimTick::new(sim_tick);
    let _tick = trace_span!("tick", n = sim_tick.get()).entered();
    world.run_session_tick();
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

/// Logs each unit that died in the tick just run, from combat's record of the tick's deaths,
/// which still names a unit that despawned as it died. A match that ended runs no damage, and its
/// record holds an older tick, which is logged already.
fn report_deaths(tick: Res<'_, SimTick>, deaths: Option<Res<'_, Deaths>>) {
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
fn report_end(ended: Query<'_, '_, &MatchEnd, Added<MatchEnd>>) {
    for &end in &ended {
        MatchEnded::of(end).log();
    }
}
