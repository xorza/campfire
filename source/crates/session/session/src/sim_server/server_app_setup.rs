use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bevy_app::{App, AppExit, First, Last, Update};
use bevy_ecs::lifecycle::Add;
use bevy_ecs::observer::On;
use bevy_ecs::query::With;
use bevy_ecs::resource::Resource;
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_ecs::system::Query;
use bevy_ecs::world::World;
use campfire_common::ExitStatus;
use campfire_host::ClientLayout;
use campfire_host::Hosting;
use campfire_host::Listening;
use campfire_host::Pace;
use campfire_host::Reports;
use campfire_host::ServerDir;
use campfire_host::{ConsoleStdio, LogSeen, MatchConsole, VitalsSampler};
use campfire_log::LogEvent;
use campfire_net_connection::Start;
use campfire_net_endpoint::{Endpoint, EndpointPlugin};
use campfire_net_link::{Linked, Server};
use campfire_net_packets::DatagramIo;
use campfire_platform::StopSignals;
use campfire_sim::MatchRate;
use campfire_vitals::ProcessReader;

use crate::local_pace::{LocalPacePlugin, PaceSystems};
use crate::paced_runner::PacedRunnerPlugin;
use crate::sim_server::ServerFrameSystems;
use crate::sim_server::server_load::ServerLoad;
use crate::sim_server::server_pace::ServerPacePlugin;
use crate::sim_server::server_vitals::ServerVitals;
use crate::sim_server::sim_server_plugins::SimServerPlugins;
use crate::sim_server::sim_server_world::{SessionOpening, SimServerWorld, StopRequest};

/// What a server's app is built from: the session it opens, its data directory, which it holds
/// locked, its `endpoint` of its IO, whose plugin the app adds and which starts with the app, and
/// how it runs (11-net-stack/api.md, An IO is added by the crate that names it).
#[derive(Debug)]
pub struct ServerAppSetup<Io: DatagramIo> {
    pub opening: SessionOpening,
    pub data: ServerDir,
    pub endpoint: Endpoint<Io>,
    pub run: ServerRun,
}

/// How a server runs and stops: in a process of its own, or on a thread of a client's, its host's
/// or its only player's.
#[derive(Debug)]
pub enum ServerRun {
    /// It logs `listening` once its transport listens, and exits once its session ends, or at a
    /// signal `stop` caught or the end of its console's input, with its code, the session left in
    /// its journal for the next start to restore (08-sessions.md, A stop is an exit, not a crash;
    /// 02-engine-core.md, A game stops as its console's input ends). Its `console`, when it has
    /// one, answers between its ticks, and its vitals sample its `process`'s, when the OS gave
    /// them.
    Dedicated {
        stop: StopSignals,
        listening: Listening,
        console: Option<Box<ConsoleStdio>>,
        process: Option<Box<dyn ProcessReader>>,
    },
    /// It runs at the clock's pace on a thread of its host's client, whose players join over the
    /// network, and exits once its session ends, or as its host asks by `stop`, which then ends
    /// its session as a stop does, its log in its data directory (08-sessions.md, The host's server
    /// runs in the client).
    Hosted { stop: Arc<AtomicBool> },
    /// It follows its client's `pace`, exits once its session ends, as its client asks by
    /// `stop`, and writes its log into its client's reports, of the data directory `reports`
    /// (08-sessions.md, The log is the local server's, published at the report's tick). With a
    /// console, its client's, which `seen` the tap of, it answers the requests its client
    /// forwards, and holds the match paused after its first tick (08-sessions.md, A console's local
    /// match starts paused).
    Local {
        stop: Arc<AtomicBool>,
        pace: Arc<Pace>,
        reports: ClientLayout,
        console: Option<Arc<LogSeen>>,
    },
}

/// Whether the client that runs the server on a thread asked it to stop.
#[derive(Resource, Debug)]
struct ClientStop(Arc<AtomicBool>);

impl<Io: DatagramIo> ServerAppSetup<Io> {
    /// The server's app: its plugins at the rate of its session, from the session's packages,
    /// that session open, and its server started on its endpoint.
    pub fn build(self) -> App {
        let Self {
            opening,
            data,
            endpoint,
            run,
        } = self;
        let tick_hz = opening.terms().tick_hz;
        let hosting = match run {
            ServerRun::Dedicated { .. } | ServerRun::Hosted { .. } => Hosting::Remote,
            ServerRun::Local { .. } => Hosting::Local,
        };
        let mut app = App::new();
        app.add_plugins((
            SimServerPlugins {
                tick_hz,
                capabilities: opening.packages().manifest().capabilities,
                hosting,
            },
            PacedRunnerPlugin,
            EndpointPlugin::<Io>::default(),
        ));
        // A dedicated or hosted server's pace stays at the session's speed, which its load caps.
        let pace = match &run {
            ServerRun::Local { pace, .. } => Arc::clone(pace),
            ServerRun::Dedicated { .. } | ServerRun::Hosted { .. } => Arc::new(Pace::default()),
        };
        app.insert_resource(ServerLoad::new(Arc::clone(&pace)));
        app.add_systems(First, ServerLoad::start.before(PaceSystems));
        app.add_systems(Last, ServerLoad::end);
        app.add_plugins(ServerPacePlugin {
            pace,
            tick_rate: MatchRate::new(tick_hz).rate(),
        });
        match run {
            ServerRun::Dedicated {
                stop,
                listening,
                console,
                process,
            } => {
                if let Some(process) = process {
                    app.world_mut()
                        .resource_mut::<VitalsSampler<ServerVitals>>()
                        .hold(process);
                }
                app.add_observer(
                    move |added: On<'_, '_, Add<Linked>>,
                          servers: Query<'_, '_, (), With<Server>>| {
                        if servers.contains(added.entity) {
                            listening.log();
                        }
                    },
                );
                if let Some(stdio) = console {
                    app.insert_resource(MatchConsole::new(None, Arc::clone(stdio.seen())));
                    app.insert_resource(*stdio);
                }
                app.add_systems(
                    Update,
                    (ServerRun::exit_due, move |world: &mut World| {
                        let ended = world
                            .get_resource::<ConsoleStdio>()
                            .is_some_and(ConsoleStdio::is_ended);
                        if stop.is_received() || ended {
                            world.write_message(AppExit::from_code(ExitStatus::Interrupted.code()));
                        }
                    })
                        .chain()
                        .after(ServerFrameSystems::Console),
                );
            }
            ServerRun::Hosted { stop } => {
                app.insert_resource(ClientStop(stop));
                app.add_systems(
                    Update,
                    ServerRun::exit_asked.after(ServerFrameSystems::Console),
                );
            }
            ServerRun::Local {
                stop,
                pace,
                reports,
                console,
            } => {
                if let Some(seen) = console {
                    let console = MatchConsole::new(Some(Arc::clone(&pace)), seen);
                    console.hold_first_tick();
                    app.insert_resource(console);
                }
                app.add_plugins(LocalPacePlugin { pace });
                app.insert_resource(ClientStop(stop));
                app.insert_resource(Reports::new(reports));
                app.add_systems(
                    Update,
                    ServerRun::exit_asked.after(ServerFrameSystems::Console),
                );
            }
        }
        app.world_mut().open_session(opening);
        app.insert_resource(data);
        let server = app.world_mut().spawn((Server, endpoint)).id();
        app.world_mut().trigger(Start { entity: server });
        app
    }
}

impl ServerRun {
    /// Exits as `SimServerWorld::exit_due` says: a dedicated server stops only once its session
    /// ended.
    fn exit_due(world: &mut World) {
        if let Some(exit) = world.exit_due(StopRequest::NotAsked) {
            world.write_message(exit);
        }
    }

    /// Exits as `SimServerWorld::exit_due` says, the client that runs the server asking it to
    /// stop.
    fn exit_asked(world: &mut World) {
        let stop = if world.resource::<ClientStop>().0.load(Ordering::Relaxed) {
            StopRequest::Asked
        } else {
            StopRequest::NotAsked
        };
        if let Some(exit) = world.exit_due(stop) {
            world.write_message(exit);
        }
    }
}
