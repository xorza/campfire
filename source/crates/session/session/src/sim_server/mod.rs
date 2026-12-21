use bevy_app::{
    App, First, FixedUpdate, Last, Plugin, PostUpdate, RunFixedMainLoop, RunFixedMainLoopSystems,
    Update,
};
use bevy_ecs::schedule::common_conditions::{not, resource_exists};
use bevy_ecs::schedule::{IntoScheduleConfigs, SystemSet};
use campfire_declarations::CapabilitySet;
use campfire_host::BotDriver;
use campfire_host::Checkpoints;
use campfire_host::ConsoleStdio;
use campfire_host::Hosting;
use campfire_host::JournalWatch;
use campfire_host::MatchConsole;
use campfire_host::Reports;
use campfire_host::SessionDir;
use campfire_host::WorkerFaults;
use campfire_math::TickRate;
use campfire_net_link::{LinkOf, LinkSystems};
use campfire_net_replication::{ReplicationSender, RoomAllocator, RoomPlugin};
use campfire_net_stack::ServerPlugins;
use campfire_runner::Session;

use crate::local_pace::PaceSystems;
use crate::net_protocol::NetProtocolPlugin;
use crate::sim_server::chat_relay::ChatRelay;
use crate::sim_server::data_filter::DataFilters;
use crate::sim_server::door::Door;
use crate::sim_server::input_record::InputRecord;
use crate::sim_server::journal_intake::JournalIntake;
use crate::sim_server::kind_shows::{KindShows, ShowSystems};
use crate::sim_server::seat::Seat;
use crate::sim_server::server_console::ServerConsole;
use crate::sim_server::server_reports::ServerReports;
use crate::sim_server::server_session::ServerSession;
use crate::sim_server::server_session::live_match::LiveMatch;
use crate::sim_server::server_session::replay_match::ReplayMatch;
use crate::sim_server::session_standing::SessionStanding;
use crate::sim_server::sim_tick_run::SimTickRun;
use crate::sim_server::spectators::Spectators;
use crate::sim_server::team_rooms::TeamRooms;

pub(crate) mod ack_sender;
mod chat_relay;
pub(crate) mod data_filter;
pub(crate) mod door;
mod input_record;
pub(crate) mod input_vitals;
mod journal_intake;
pub(crate) mod kind_shows;
pub(crate) mod lobby;
pub(crate) mod offering;
pub(crate) mod pending_replay;
pub(crate) mod pending_restore;
pub(crate) mod receipts;
pub(crate) mod seat;
pub(crate) mod server_app_setup;
pub(crate) mod server_console;
mod server_load;
pub(crate) mod server_pace;
mod server_reports;
pub(crate) mod server_session;
pub(crate) mod server_vitals;
pub(crate) mod session_standing;
pub(crate) mod sim_server_plugins;
pub(crate) mod sim_server_world;
pub(crate) mod sim_tick_run;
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
        app.insert_resource(SessionStanding::OPENING);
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
                ChatRelay::relay,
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
            JournalIntake::take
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
        // After every step of `Update`, a dedicated server's exit among them, which ends the
        // session; an app's lister reads it in `Last`.
        app.add_systems(PostUpdate, SessionStanding::follow);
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
                InputRecord::record.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
                ServerReports::catch_up.in_set(RunFixedMainLoopSystems::AfterFixedMainLoop),
                ServerReports::dropped_time.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
            )
                .distributive_run_if(ServerSession::live),
        );
        app.add_systems(
            FixedUpdate,
            (
                BotDriver::drive.run_if(BotDriver::drives),
                SimTickRun::run,
                // Right after the tick, before any entry of the next.
                LiveMatch::at_boundary.run_if(ServerSession::live),
                ServerReports::deaths,
                ServerReports::end,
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
                .after(SimTickRun::run)
                .before(LiveMatch::at_boundary)
                .in_set(SimTickSystems),
        );
        app.configure_sets(FixedUpdate, SimTickSystems.run_if(SimTickRun::is_due));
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
                .after(LiveMatch::at_boundary)
                .before(ServerReports::deaths),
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
