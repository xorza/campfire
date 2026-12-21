use std::sync::Arc;

use bevy_app::{App, AppExit, First, FixedUpdate, Last, PreUpdate, Startup, Update};
use bevy_ecs::entity::Entity;
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_ecs::schedule::common_conditions::{not, on_message, resource_changed, resource_exists};
use bevy_ecs::world::World;
use campfire_bots::BotScript;
use campfire_capabilities::{MatchKind, MatchSetup, Release};
use campfire_common::SegmentSeed;
use campfire_declarations::Role;
use campfire_host::ClientDir;
use campfire_host::ConsoleStdio;
use campfire_host::Hosting;
use campfire_host::JoinRole;
use campfire_host::KnownCommanded;
use campfire_host::Os;
use campfire_host::PlayerSigner;
use campfire_host::ReceiptWriter;
use campfire_host::SentInputs;
use campfire_host::ServerPin;
use campfire_host::TickRun;
use campfire_host::WorkerFaults;
use campfire_host::{JoinState, Joining};
use campfire_host::{ReceivedTick, ShownTick};
use campfire_net_connection::Client;
use campfire_net_interpolation::InterpolationSystems;
use campfire_net_link::Link;
use campfire_net_prediction::{PredictionSetup, RollbackSystems};
use campfire_net_replication::{ReplicationReceiver, ReplicationSystems};
use campfire_net_stack::ClientPlugins;
use campfire_net_timeline::{Rollback, TimelineSystems};
use campfire_package::ModePackages;
use campfire_protocol::{PlayerName, Signer};
use campfire_runner::{SessionRules, TermsError};
use campfire_sim::MatchRate;

use crate::net_protocol::NetProtocolPlugin;
use crate::sim_client::bot_leave::BotLeave;
use crate::sim_client::client_chat::ClientChat;
use crate::sim_client::client_console::ClientConsole;
use crate::sim_client::client_pace::ClientPace;
use crate::sim_client::client_reports::ClientReports;
use crate::sim_client::join_link::{JoinLink, LeaveRequest, PendingJournalCommands};
use crate::sim_client::pending_orders::PendingOrders;
use crate::sim_client::predicted_tick::PredictedTick;
use crate::sim_client::tick_follow::TickFollow;

pub(crate) mod bot_leave;
pub(crate) mod client_chat;
pub(crate) mod client_console;
mod client_pace;
mod client_reports;
pub(crate) mod join_link;
pub(crate) mod pending_orders;
mod predicted_tick;
mod tick_follow;

/// A client never holds the segment seed: it predicts movement, never a random outcome.
const PREDICTION_SEED: SegmentSeed = SegmentSeed::ZERO;

/// Plays a session on a network stack client: answers the server's offer with a delegation of a
/// session key, sends the player's orders, or those of its bot script, as chained inputs, signed
/// once per message with the session key, and runs the sim in every fixed tick, rollbacks included,
/// with the player's own inputs, on the units the client predicts. Its install adds the network
/// stack's client at the server's tick, the protocol, and the prediction, and moves the session's
/// key into the app, its one owner; its app adds its frame loop or clock, and its link's
/// endpoint: a UDP socket's, or the emulator's in the process.
#[derive(Debug)]
pub struct SimClientSetup {
    /// The signer of the player's Nostr identity, which signs the delegation.
    pub main: Arc<Signer>,
    /// The player's name, which the delegation carries.
    pub name: Option<PlayerName>,
    /// The signer of this session's key, which the delegation lets sign the player's inputs.
    pub session: Signer,
    pub server: ServerPin,
    /// Whether the player plays a player slot or watches.
    pub role: JoinRole,
    /// Where the server runs.
    pub hosting: Hosting,
    /// The packages of the mode it plays, which must run at the server's rate: `check`.
    pub packages: Arc<ModePackages>,
    /// Its clock, at which the delegation is made, and so expires, and its random bytes.
    pub os: Os,
    /// The client's data directory, held locked, where it writes the newest receipt of its
    /// session; none writes none.
    pub data: Option<Arc<ClientDir>>,
    /// The order script the client plays for the player, which leaves after the tick the script
    /// ends at when it names one; none for a player's own orders.
    pub bot: Option<BotScript>,
}

impl SimClientSetup {
    /// An error when its packages do not run at the rate its server is pinned to, as a listing
    /// may name a rate the mode does not run at. Its caller checks before it adds the plugin.
    pub fn check(&self) -> Result<(), TermsError> {
        SessionRules::of(&self.packages).runs_at(self.server.tick_hz)
    }

    /// Spawns the client's entity, which its link and its connect name, in a world it was
    /// installed in, where a client comes with its replication's receiver.
    pub fn spawn(world: &mut World) -> Entity {
        world.spawn((Client, Link::default())).id()
    }

    /// Installs the client into `app`, which takes the session's signer.
    pub fn install(self, app: &mut App) {
        assert!(
            self.check().is_ok(),
            "a client's packages run at its server's pinned rate, which its caller checks"
        );
        let rate = MatchRate::new(self.server.tick_hz);
        app.add_plugins(ClientPlugins {
            tick_rate: rate.rate(),
        });
        app.add_plugins(NetProtocolPlugin {
            capabilities: self.packages.manifest().capabilities,
        });
        app.insert_resource(PredictionSetup::default());
        app.register_required_components::<Client, ReplicationReceiver>();
        let world = app.world_mut();
        let packages = &self.packages;
        // A client runs no scripts: it predicts only its own player's units.
        let setup = MatchSetup::new(PREDICTION_SEED, rate, Role::Client);
        Release::build(world, setup, packages.books(rate), MatchKind::Predicting);
        PredictedTick::mark_unpredicted(world);
        world.insert_resource(PlayerSigner(self.session));
        world.insert_resource(self.hosting);
        world.insert_resource(self.os.clone());
        world.insert_resource(JoinState::new(Joining {
            main: Arc::clone(&self.main),
            name: self.name.clone(),
            server: self.server,
            role: self.role,
            packages: Arc::clone(packages),
        }));
        world.init_resource::<SentInputs>();
        world.init_resource::<KnownCommanded>();
        world.init_resource::<ReceivedTick>();
        world.init_resource::<ShownTick>();
        world.init_resource::<TickRun>();
        if let Some(data) = &self.data {
            world.insert_resource(ReceiptWriter::start(Arc::clone(data)));
        }
        if let Some(script) = &self.bot {
            app.insert_resource(script.clone());
            if let Some(after) = script.end() {
                app.insert_resource(BotLeave::new(after));
                app.add_systems(Update, BotLeave::leave);
            }
        }
        app.init_resource::<PendingOrders>();
        app.init_resource::<ClientChat>();
        app.init_resource::<PendingJournalCommands>();
        app.init_resource::<WorkerFaults>();
        app.add_systems(Startup, PredictedTick::bound_frames);
        app.add_observer(JoinLink::lose);
        // The systems on the join state run in the order of a link's life, as one frame may bring
        // an offer and the match's start; none reads what another's commands make, so the order
        // needs no sync point. A death of the frame logs at the tick of the join state they leave.
        // The faults of the frame apply last. The frame goes after the stack's own, as a server's
        // does (02-engine-core.md, The server's frame declares its order).
        let link = (
            JoinLink::retry,
            JoinLink::send_leave.run_if(resource_exists::<LeaveRequest>),
            JoinLink::send_saves,
            JoinLink::send_watch_teams.run_if(resource_changed::<JoinState>),
            JoinLink::receive_loaded.after(PendingOrders::receive_acks),
            JoinLink::answer_offer,
            JoinLink::receive_dismissed,
            JoinLink::receive_match_start,
            JoinLink::receive_watch_start,
            ClientPace::follow,
            JoinLink::receive_receipt,
        )
            .chain_ignore_deferred();
        app.add_systems(
            Update,
            (
                (
                    link,
                    PendingOrders::receive_acks,
                    (ClientChat::send, ClientChat::receive)
                        .chain()
                        .after(JoinLink::receive_receipt),
                    ClientReports::end,
                    ClientReports::deaths.after(JoinLink::receive_receipt),
                ),
                ReceiptWriter::report_failure,
                WorkerFaults::watch,
            )
                .chain()
                .after(InterpolationSystems::All),
        );
        // A console's requests go out and its replies come in after the frame's own steps; a
        // run's waits for the state the frame received.
        app.add_systems(
            Update,
            (
                ClientConsole::take_stdio.run_if(resource_exists::<ConsoleStdio>),
                ClientConsole::forward,
                ClientConsole::receive,
                ClientConsole::release,
                ClientConsole::send_stdio.run_if(resource_exists::<ConsoleStdio>),
            )
                .chain()
                .distributive_run_if(resource_exists::<ClientConsole>)
                .after(WorkerFaults::watch),
        );
        app.add_systems(
            Last,
            ReceiptWriter::close_at_exit.run_if(on_message::<AppExit>),
        );
        app.add_systems(First, (ClientReports::frame, PendingOrders::follow));
        app.add_systems(
            PreUpdate,
            (TickFollow::received, TickFollow::watched)
                .chain()
                .after(ReplicationSystems::Receive),
        );
        app.add_systems(PreUpdate, TickFollow::shown.after(TimelineSystems::Advance));
        app.add_systems(
            PreUpdate,
            PredictedTick::rewrite_after_rollback
                .after(RollbackSystems::Prepare)
                .before(RollbackSystems::Rollback)
                .run_if(Rollback::is_active),
        );
        // A frame's orders go out once, stamped for its last tick, the one it predicts: a frame
        // that runs several ticks sends at its end, so an order stamped for its first would lose
        // the lead of the ticks after it (11-net-stack/time.md, An input is stamped for the
        // frame's last tick).
        app.add_systems(
            FixedUpdate,
            (
                PendingOrders::send
                    .run_if(not(Rollback::is_active))
                    .run_if(PredictedTick::is_last_of_frame),
                PredictedTick::run,
            )
                .chain()
                .run_if(JoinLink::is_playing),
        );
    }
}
