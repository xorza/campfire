use core::mem;
use core::net::SocketAddr;
use core::num::NonZeroU32;
use core::time::Duration;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use bevy_app::{App, FixedMainScheduleOrder, FixedUpdate, PluginsState, Update};
use bevy_ecs::entity::Entity;
use bevy_ecs::schedule::{Schedule, Schedules};
use bevy_ecs::world::{EntityRef, EntityWorldMut, World};
use bevy_time::{Real, Time, TimePlugin, TimeUpdateStrategy};
use campfire_log::internals::LogCheck;
use campfire_math::TickRate;
use campfire_net_connection::{
    Client, Connect, Connected, Connecting, Disconnect, Disconnected, Start,
};
use campfire_net_core::Instant as NetInstant;
use campfire_net_core::NetTick;
use campfire_net_core::TimeSource;
use campfire_net_emulator::{
    DuplexModel, EmulatedLinkId, EmulatedNetwork, EmulatedPair, StreamSeed,
};
use campfire_net_endpoint::Endpoint;
use campfire_net_link::{Link, LinkOf, RemoteAddress, Server, Unlinked};
use campfire_net_packets::{EmulatedWires, EndpointPieces, EndpointSetup, PacketSessionSetup};
use campfire_net_timeline::LocalTimeline;
use campfire_net_udp::{
    AdmissionSetup, ServerIdentity, ServerTrust, UdpClient, UdpServer, UdpSetup,
};
use campfire_schedule::{ScheduleExt, SchedulesExt};
use tracing::error_span;

use crate::app_id::AppId;
use crate::app_schedule::AppSchedule;
use crate::client_kind::ClientKind;
use crate::fixed_run::{AfterFixedUpdate, BeforeFixedUpdate, FixedRun};
use crate::remote_client::RemoteClient;
use crate::stack_layer::StackLayer;
use crate::stepper_setup::{Init, StepperSetup};

/// The order in which the apps of one step run, and the frames of `run_for` that fall together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepOrder {
    ClientsFirst,
    ServerFirst,
}

/// A server's app and its server entity, which its endpoint and its links belong to.
#[derive(Debug)]
struct ServerApp {
    app: App,
    entity: Entity,
}

/// The server's app, where it is in its life: none once stopped, so nothing reads an app that is
/// not the server's.
#[derive(Debug)]
enum ServerSlot {
    /// Built, and not started yet.
    Built(ServerApp),
    Running(ServerApp),
    /// Ended by `stop_server`: it runs no frame until `restart_server`.
    Stopped,
}

impl ServerSlot {
    const fn get(&self) -> Option<&ServerApp> {
        match self {
            Self::Built(server) | Self::Running(server) => Some(server),
            Self::Stopped => None,
        }
    }

    const fn get_mut(&mut self) -> Option<&mut ServerApp> {
        match self {
            Self::Built(server) | Self::Running(server) => Some(server),
            Self::Stopped => None,
        }
    }

    /// The server, which every accessor of it reads.
    ///
    /// # Panics
    ///
    /// When the server is stopped.
    const fn held(&self) -> &ServerApp {
        self.get().expect("the server is stopped")
    }

    /// The server, as `held` gives it, to change.
    const fn held_mut(&mut self) -> &mut ServerApp {
        self.get_mut().expect("the server is stopped")
    }
}

/// One server app and one app for each remote client, linked over a [`EmulatedNetwork`], with the
/// stack `S` on each side (11-net-stack/testing.md, A discrete-event stepper holds the time)
/// (11-net-stack/testing.md, The stepper's remote clients are all plain or all sealed).
///
/// Every remote client is of one kind: a plain packet session or a sealed one of the UDP protocol,
/// which the server's one endpoint takes. The server's endpoint spawns its link to each client at
/// the client's first packet, with the parts the stack's layers require of it.
///
/// The stepper holds one virtual time. `step` and `advance_time` move every app's clock together;
/// `run_for` runs each app on its own frame interval, clock drift and stalls, frame by frame in
/// the order their frames fall. Each app's stack clock is on its default `ClockSource::Auto`,
/// which follows the time the stepper hands to its `TimeUpdateStrategy`, so every endpoint runs
/// its pass in the frame.
///
/// It holds the process's log check, started before its apps and dropped after them, so a test
/// fails on each event at Warn or Error its apps logged and it did not take
/// (11-net-stack/testing.md, The stepper checks what its apps log).
#[derive(Debug)]
pub struct Stepper<S> {
    stack: S,
    server: ServerSlot,
    clients: Vec<RemoteClient>,
    /// The kind of every remote client.
    remote: ClientKind,
    frame_interval: Duration,
    tick_rate: TickRate,
    /// The most frames `init` steps for its clients to be ready.
    ready_frames: usize,
    /// The OS moment the stepper's time counts from, which every app's driven time is offset by.
    origin: Instant,
    /// The stepper's virtual time.
    now: Duration,
    server_schedule: AppSchedule,
    /// The network every remote client links over, on the stepper's time.
    network: EmulatedNetwork,
    /// How each new remote client's link carries packets.
    link: DuplexModel,
    /// The root of the run's streams: the server's random bytes at each of its starts, and each
    /// remote client's link and random bytes at each of its links, take a split of it in the
    /// order they are made (11-net-stack/testing.md, A stream's seed is drawn from its parent's,
    /// and a seed is spent once).
    seed: StreamSeed,
    /// The packet sessions of every endpoint.
    packet_session: PacketSessionSetup,
    /// Makes the identity of the server's sealed endpoint at each start.
    identity: fn() -> ServerIdentity,
    /// The ALPN of every sealed link.
    alpn: &'static [u8],
    /// Last, so it drops after the apps and sees what they log as they drop.
    log: LogCheck,
}

impl<S: StackLayer> Stepper<S> {
    pub fn new(stack: S, setup: StepperSetup) -> Self {
        let log = LogCheck::start();
        assert!(
            setup.frame_interval > Duration::ZERO && setup.server_frame_interval > Duration::ZERO,
            "a frame interval is positive"
        );
        assert!(
            setup.ready_frames > 0,
            "a client is ready in a frame at least"
        );
        let mut stepper = Self {
            stack,
            server: ServerSlot::Stopped,
            clients: vec![],
            remote: setup.kind,
            frame_interval: setup.frame_interval,
            tick_rate: setup.tick_rate,
            ready_frames: setup.ready_frames,
            origin: Instant::now(),
            now: Duration::ZERO,
            server_schedule: AppSchedule::new(setup.server_frame_interval, Duration::ZERO),
            network: EmulatedNetwork::new(TimeSource::Driven),
            link: setup.link,
            seed: setup.seed,
            packet_session: setup.packet_session,
            identity: setup.identity,
            alpn: setup.alpn,
            log,
        };
        stepper.server = ServerSlot::Built(stepper.build_server());
        for _ in 0..setup.clients {
            stepper.add_remote_client();
        }
        if setup.init == Init::Ready {
            stepper.init();
        }
        stepper
    }

    /// A server's app with the stack's plugins and protocol, and its entity with the endpoint of
    /// the stepper's kind, which takes the remote clients' links.
    fn build_server(&mut self) -> ServerApp {
        let mut app = App::new();
        self.stack.shared(&mut app, self.tick_rate);
        self.stack.server(&mut app);
        Self::assert_base(&app);
        self.stack.protocol(&mut app);
        app.init_resource::<FixedRun>()
            .add_systems(BeforeFixedUpdate, FixedRun::run)
            .world_mut()
            .resource_mut::<FixedMainScheduleOrder>()
            .insert_before(FixedUpdate, BeforeFixedUpdate);
        let endpoint = Endpoint::from(match self.remote {
            ClientKind::Udp => UdpServer::new((self.identity)(), self.udp_setup()).emulated(
                AdmissionSetup::new(NonZeroU32::MAX, NonZeroU32::MAX, Duration::from_secs(1)),
                self.seed.split(),
            ),
            ClientKind::Plain => EndpointPieces::plain_server(EndpointSetup {
                packet_session: self.packet_session,
                conditioner: None,
            }),
        });
        let entity = app.world_mut().spawn((Server, endpoint)).id();
        ServerApp { app, entity }
    }

    /// Asserts that `app` holds the base every stack adds, which the stepper's clocks take.
    fn assert_base(app: &App) {
        assert!(
            app.is_plugin_added::<TimePlugin>(),
            "a stack adds Bevy's time and the one-thread task pools, as `ConnectionLayer` does"
        );
    }

    /// Adds a remote client of the stepper's kind with its own app and link, and returns its
    /// index.
    pub fn add_remote_client(&mut self) -> usize {
        let client_id = self.clients.len();
        let mut app = self.new_client_app(client_id);
        let pair = self.emulated_pair();
        let wire = pair.client.link();
        let address = pair.client.client_address();
        let endpoint = self.client_endpoint(pair);
        let entity = app
            .world_mut()
            .spawn((Client, Link::default(), endpoint))
            .id();
        self.clients.push(RemoteClient {
            app,
            entity,
            address,
            wire,
            schedule: AppSchedule::new(self.frame_interval, self.now),
        });
        client_id
    }

    /// The client end of `pair` for a remote client, whose server end goes to the server's
    /// endpoint.
    fn client_endpoint(&mut self, pair: EmulatedPair) -> Endpoint<EmulatedWires> {
        self.server_mut()
            .get::<Endpoint<EmulatedWires>>()
            .expect("the server holds its endpoint")
            .handle()
            .add(pair.server);
        match self.remote {
            ClientKind::Udp => {
                let tls_key = (self.identity)().tls_key();
                let trust = ServerTrust::pinned(tls_key.expect("the server presents a raw key"));
                let client = UdpClient::new(trust, self.udp_setup());
                Endpoint::from(client.emulated(pair.client, self.seed.split()))
            }
            ClientKind::Plain => Endpoint::from(EndpointPieces::plain_client(
                pair.client,
                EndpointSetup {
                    packet_session: self.packet_session,
                    conditioner: None,
                },
            )),
        }
    }

    fn udp_setup(&self) -> UdpSetup {
        let mut setup = UdpSetup::new(self.alpn);
        setup.packet_session = self.packet_session;
        setup
    }

    /// Remote client `client`'s app with the stack's plugins and protocol, finished.
    fn new_client_app(&self, client: usize) -> App {
        let mut client_app = App::new();
        self.stack.shared(&mut client_app, self.tick_rate);
        self.stack.client(&mut client_app, client);
        Self::assert_base(&client_app);
        self.stack.protocol(&mut client_app);
        client_app
            .init_resource::<FixedRun>()
            .add_systems(AfterFixedUpdate, FixedRun::run)
            .world_mut()
            .resource_mut::<FixedMainScheduleOrder>()
            .insert_after(FixedUpdate, AfterFixedUpdate);
        client_app.finish();
        client_app.cleanup();
        Self::run_strictly(&mut client_app);
        client_app
    }

    /// Makes `app`'s `Update` and `FixedUpdate` strict, so an ambiguity of the stack or a test
    /// fails the build of its schedule, and each of its other schedules fails on a redundant edge
    /// (11-net-stack/testing.md, The stepper runs Campfire's strict schedules), and runs each of
    /// its schedules on one thread, so systems with no order between them keep one order in every
    /// run: again here, as a test adds systems after the app finished, and a system of a new label
    /// makes a schedule `OneThreadPlugins` never saw.
    fn run_strictly(app: &mut App) {
        app.edit_schedule(Update, Schedule::make_strict);
        app.edit_schedule(FixedUpdate, Schedule::make_strict);
        let mut schedules = app.world_mut().resource_mut::<Schedules>();
        schedules.make_hierarchy_strict();
        schedules.run_on_one_thread();
    }

    /// A new emulated link for a remote client, its draws a stream of their own.
    fn emulated_pair(&mut self) -> EmulatedPair {
        self.network.pair(self.link.clone(), self.seed.split())
    }

    /// Connects remote client `client` again over a new emulated link and a new endpoint,
    /// without stepping. The server's link to it is a new entity, as a reconnect is: the
    /// connection layer despawned the old one when it disconnected.
    pub fn reconnect(&mut self, client: usize) {
        self.relink(client);
        let client_entity = self.clients[client].entity;
        self.clients[client]
            .app
            .world_mut()
            .trigger(Connect::from(client_entity));
    }

    /// Gives remote client `client` a new emulated link and a new endpoint to the server, as a
    /// network that works again does, without asking it to connect: a client that tries its link
    /// again connects through it.
    pub fn relink(&mut self, client: usize) {
        let client_entity = self.clients[client].entity;
        let pair = self.emulated_pair();
        self.clients[client].wire = pair.client.link();
        self.clients[client].address = pair.client.client_address();
        let endpoint = self.client_endpoint(pair);
        self.clients[client]
            .app
            .world_mut()
            .entity_mut(client_entity)
            .insert(endpoint);
    }

    /// Disconnects remote client `client` through its stack, and steps until the server despawns
    /// its link to it: the client's packet session closes, and its close ends the server's.
    pub fn disconnect(&mut self, client: usize) {
        let client_entity = self.clients[client].entity;
        let client_of = self.client_of_entity(client);
        self.clients[client]
            .app
            .world_mut()
            .trigger(Disconnect::from(client_entity));
        let frames = self.ready_frames;
        self.step_until(frames, "the server despawns its link", |stepper| {
            stepper.server_world().get_entity(client_of).is_err()
        });
    }

    /// Starts the server, connects every client and steps once, then until each is connected and
    /// ready: a ready server has run its first frame, its setup with it, with no client as with
    /// any, so a frame after `init` costs what a frame costs.
    ///
    /// # Panics
    ///
    /// When a client is not ready after the setup's `ready_frames`, naming it and its state.
    pub fn init(&mut self) {
        self.connect();
        self.step(1, self.tick_rate.period(), StepOrder::ClientsFirst);
        let frames = self.ready_frames;
        if let Some(waiting) = self.step_while(frames - 1, Self::waiting_client) {
            panic!("{waiting} after {frames} frames");
        }
    }

    /// Steps a tick's period at a time until `done`, which it asks before each step.
    ///
    /// # Panics
    ///
    /// When `done` does not hold after `frames` steps, naming `what` it waited for.
    pub fn step_until(&mut self, frames: usize, what: &str, mut done: impl FnMut(&Self) -> bool) {
        let waiting = |stepper: &Self| (!done(stepper)).then(|| what.to_owned());
        if let Some(waiting) = self.step_while(frames, waiting) {
            panic!("{waiting}: not after {frames} frames");
        }
    }

    /// Steps a tick's period at a time while `waiting` names what the stepper waits for, at most
    /// `frames` steps, and returns what it waits for still.
    fn step_while(
        &mut self,
        frames: usize,
        mut waiting: impl FnMut(&Self) -> Option<String>,
    ) -> Option<String> {
        for _ in 0..frames {
            waiting(self)?;
            self.step(1, self.tick_rate.period(), StepOrder::ClientsFirst);
        }
        waiting(self)
    }

    /// Starts the server, unless it runs, and asks every client to connect, without stepping.
    pub fn connect(&mut self) {
        if matches!(self.server, ServerSlot::Built(_)) {
            self.start_server();
        }
        for client in 0..self.clients.len() {
            self.connect_client(client);
        }
    }

    /// Asks remote client `client` to connect, without stepping.
    pub fn connect_client(&mut self, client: usize) {
        let now = self.instant(AppId::Client(client));
        let client = &mut self.clients[client];
        let world = client.app.world_mut();
        world.resource_mut::<Time<Real>>().update_with_instant(now);
        world.trigger(Connect {
            entity: client.entity,
        });
    }

    /// Whether every client is connected and ready, as the stack's layers say: the one statement
    /// of readiness, which `init` waits for.
    pub fn is_ready(&self) -> bool {
        self.waiting_client().is_none()
    }

    /// The first client that is not connected and ready yet, described with its state.
    fn waiting_client(&self) -> Option<String> {
        let state = |entity: EntityRef<'_>, world: &World| {
            if entity.contains::<Connected>() {
                (!self.stack.is_ready(world)).then_some("connected but not ready")
            } else if entity.contains::<Connecting>() {
                Some("connecting")
            } else if entity.contains::<Disconnected>() {
                Some("disconnected")
            } else {
                Some("not connecting")
            }
        };
        (0..self.clients.len()).find_map(|i| {
            let world = self.clients[i].app.world();
            state(world.entity(self.clients[i].entity), world)
                .map(|state| format!("client {i} is {state}"))
        })
    }

    /// Finishes and starts a server that is built, once.
    fn start_server(&mut self) {
        let ServerSlot::Built(mut server) = mem::replace(&mut self.server, ServerSlot::Stopped)
        else {
            panic!("a server starts once it is built, and once");
        };
        if matches!(
            server.app.plugins_state(),
            PluginsState::Ready | PluginsState::Adding
        ) {
            server.app.finish();
            server.app.cleanup();
        }
        Self::run_strictly(&mut server.app);
        // The first run of Bevy's time system reads it.
        let now = self.instant(AppId::Server);
        let world = server.app.world_mut();
        world.resource_mut::<Time<Real>>().update_with_instant(now);
        // The server's endpoint links at its `LinkStart`, and the server starts once linked.
        world.trigger(Start {
            entity: server.entity,
        });
        world.flush();
        self.server = ServerSlot::Running(server);
    }

    /// Ends the server's app, as a crash does: its world drops, and it runs no frame until
    /// `restart_server`. Its links' wires stay, and carry nothing to it.
    pub fn stop_server(&mut self) {
        self.server = ServerSlot::Stopped;
    }

    /// Starts a new server app in place of the old one, which it ends first, as a process that
    /// starts again does: `prepare` changes its world once it started, before its first frame, and
    /// each remote client gets a new link to it, through which it connects once it tries again.
    pub fn restart_server(&mut self, prepare: impl FnOnce(&mut World)) {
        self.stop_server();
        self.server = ServerSlot::Built(self.build_server());
        self.start_server();
        prepare(self.server_world_mut());
        for client in 0..self.clients.len() {
            self.relink(client);
        }
    }

    /// Runs `n` steps of `interval`, every app once a step in `order`, unless it is stalled.
    pub fn step(&mut self, n: usize, interval: Duration, order: StepOrder) {
        for _ in 0..n {
            self.advance_time(interval);
            let clients = self.clients.len();
            for slot in 0..=clients {
                let app = match order {
                    StepOrder::ClientsFirst if slot == clients => AppId::Server,
                    StepOrder::ClientsFirst => AppId::Client(slot),
                    StepOrder::ServerFirst if slot == 0 => AppId::Server,
                    StepOrder::ServerFirst => AppId::Client(slot - 1),
                };
                if self.runs(app) && !self.schedule(app).is_stalled(self.now) {
                    self.update(app);
                    let now = self.now;
                    self.schedule_mut(app).ran_at(now);
                }
            }
        }
    }

    /// Runs `n` frame intervals, clients first.
    pub fn frame_step(&mut self, n: usize) {
        self.step(n, self.frame_interval, StepOrder::ClientsFirst);
    }

    /// Runs `run` on client `client`'s world in its next fixed tick, right after its
    /// `FixedUpdate`, as a game spawns from its simulation, where the tick is the one both peers
    /// agree on, and returns what it returned: the next frame runs it.
    ///
    /// # Panics
    ///
    /// When the frame runs no fixed tick on the client, as when its schedule stalls it.
    pub fn client_fixed_update<R: Send + 'static>(
        &mut self,
        client: usize,
        run: impl FnOnce(&mut World) -> R + Send + 'static,
    ) -> R {
        let out = Arc::new(Mutex::new(None));
        let sink = Arc::clone(&out);
        let mut fixed_run = self.clients[client]
            .app
            .world_mut()
            .resource_mut::<FixedRun>();
        fixed_run.set(Box::new(move |world: &mut World| {
            *sink.lock().unwrap() = Some(run(world));
        }));
        self.frame_step(1);
        out.lock()
            .unwrap()
            .take()
            .expect("the client's frame runs a fixed tick")
    }

    /// Runs `app`'s next frame alone: the stepper's time moves to it, when it is due later, and
    /// no other app runs a frame meanwhile.
    pub fn frame(&mut self, app: AppId) {
        assert!(self.runs(app), "a stopped server runs no frame");
        let at = self.schedule(app).frame_at(self.now);
        self.advance_time(at - self.now);
        self.schedule_mut(app).ran_at(at);
        self.update(app);
    }

    /// Whether `app` runs frames: a client always, the server unless stopped.
    fn runs(&self, app: AppId) -> bool {
        app != AppId::Server || self.server.get().is_some()
    }

    /// Runs `run` on the server's world in its next fixed tick, right before its `FixedUpdate`,
    /// as the sim changes its state in its tick, so the tick's systems read the change, which one
    /// made between ticks may never reach. The frames that follow run it; none runs here.
    pub fn server_fixed_update(&mut self, run: impl FnOnce(&mut World) + Send + 'static) {
        let world = self.server_world_mut();
        world.resource_mut::<FixedRun>().set(Box::new(run));
    }

    fn update(&mut self, app: AppId) {
        match app {
            AppId::Server => {
                let server = &mut self.server.held_mut().app;
                error_span!("server").in_scope(|| server.update());
            }
            AppId::Client(i) => error_span!("client", ?i).in_scope(|| self.clients[i].app.update()),
        }
    }

    /// Moves the stepper's time and every app's clock by `duration`, each at its drift, without
    /// running a frame.
    pub fn advance_time(&mut self, duration: Duration) {
        self.now += duration;
        self.network.set_time(NetInstant::from_elapsed(self.now));
        self.server_schedule.advance_to(self.now);
        let server_now = self.instant(AppId::Server);
        if let Some(server) = self.server.get_mut() {
            server
                .app
                .insert_resource(TimeUpdateStrategy::ManualInstant(server_now));
        }
        for i in 0..self.clients.len() {
            self.clients[i].schedule.advance_to(self.now);
            let client_now = self.instant(AppId::Client(i));
            self.clients[i]
                .app
                .insert_resource(TimeUpdateStrategy::ManualInstant(client_now));
        }
    }

    /// Runs every app on its own frame interval for `duration`, frame by frame in the order their
    /// frames fall; frames that fall together run in `ties`' order, the clients by index.
    pub fn run_for(&mut self, duration: Duration, ties: StepOrder) {
        let end = self.now + duration;
        loop {
            let apps = (0..self.clients.len())
                .map(AppId::Client)
                .chain(core::iter::once(AppId::Server))
                .filter(|&app| self.runs(app));
            let Some((at, app)) = apps
                .map(|app| (self.schedule(app).frame_at(self.now), app))
                .filter(|(at, _)| *at <= end)
                .min_by_key(|(at, app)| {
                    let server = matches!(app, AppId::Server);
                    (*at, server == (ties == StepOrder::ClientsFirst))
                })
            else {
                break;
            };
            self.advance_time(at - self.now);
            self.schedule_mut(app).ran_at(at);
            self.update(app);
        }
        self.advance_time(end - self.now);
    }

    /// Sets the time between `app`'s frames in `run_for`.
    pub fn set_frame_interval(&mut self, app: AppId, interval: Duration) {
        assert!(interval > Duration::ZERO, "a frame interval is positive");
        self.schedule_mut(app).frame_interval = interval;
    }

    /// Makes `app`'s clock run `drift_ppm` parts per million faster than the stepper's from now,
    /// or slower when negative.
    pub fn set_clock_drift(&mut self, app: AppId, drift_ppm: i32) {
        let now = self.now;
        self.schedule_mut(app).set_drift(drift_ppm, now);
    }

    /// Runs no frame of `app` for `duration` from now, as a debugger, a GC pause or a phone in
    /// the background holds it, while its clock and the other apps go on.
    pub fn stall(&mut self, app: AppId, duration: Duration) {
        let until = self.now + duration;
        let schedule = self.schedule_mut(app);
        schedule.stalled_until = schedule.stalled_until.max(until);
    }

    /// The OS-offset instant that `app`'s clock reads now.
    fn instant(&self, app: AppId) -> Instant {
        self.origin + self.schedule(app).local
    }

    fn schedule(&self, app: AppId) -> &AppSchedule {
        match app {
            AppId::Server => &self.server_schedule,
            AppId::Client(i) => &self.clients[i].schedule,
        }
    }

    fn schedule_mut(&mut self, app: AppId) -> &mut AppSchedule {
        match app {
            AppId::Server => &mut self.server_schedule,
            AppId::Client(i) => &mut self.clients[i].schedule,
        }
    }
}

impl<S> Stepper<S> {
    /// The check of what its apps log at Warn and Error, from which a test takes the events it
    /// causes.
    pub const fn log_check(&self) -> &LogCheck {
        &self.log
    }

    /// The stack, to change what it gives the apps it adds from now on.
    pub const fn stack_mut(&mut self) -> &mut S {
        &mut self.stack
    }

    pub const fn server_app(&self) -> &App {
        &self.server.held().app
    }

    pub const fn server_app_mut(&mut self) -> &mut App {
        &mut self.server.held_mut().app
    }

    pub fn client_app(&self, client: usize) -> &App {
        &self.clients[client].app
    }

    /// The app `id` names.
    pub fn app(&self, id: AppId) -> &App {
        match id {
            AppId::Server => self.server_app(),
            AppId::Client(client) => self.client_app(client),
        }
    }

    pub fn client_app_mut(&mut self, client: usize) -> &mut App {
        &mut self.clients[client].app
    }

    /// The server's world.
    pub fn server_world(&self) -> &World {
        self.server_app().world()
    }

    /// The server's world, to change.
    pub fn server_world_mut(&mut self) -> &mut World {
        self.server_app_mut().world_mut()
    }

    /// Client `client`'s world.
    pub fn client_world(&self, client: usize) -> &World {
        self.clients[client].app.world()
    }

    /// Client `client`'s world, to change.
    pub fn client_world_mut(&mut self, client: usize) -> &mut World {
        self.clients[client].app.world_mut()
    }

    /// Every app: each remote client's, then the server's.
    pub fn apps_mut(&mut self) -> impl Iterator<Item = &mut App> {
        self.clients
            .iter_mut()
            .map(|client| &mut client.app)
            .chain(core::iter::once(&mut self.server.held_mut().app))
    }

    /// The number of remote clients.
    pub const fn client_count(&self) -> usize {
        self.clients.len()
    }

    pub const fn server_entity(&self) -> Entity {
        self.server.held().entity
    }

    pub fn client_entity(&self, client: usize) -> Entity {
        self.clients[client].entity
    }

    /// The address of remote client `client`'s link, at which the server's link to it is.
    pub fn client_address(&self, client: usize) -> SocketAddr {
        self.clients[client].address
    }

    /// The server's link to remote client `client`: the one of its packet session that has not
    /// unlinked, else its last.
    pub fn client_of_entity(&self, client: usize) -> Entity {
        self.try_client_of_entity(client)
            .unwrap_or_else(|| panic!("the server has no link to client {client} yet"))
    }

    /// The server's link to remote client `client`, as `client_of_entity` finds it, once the
    /// server spawned one.
    pub fn try_client_of_entity(&self, client: usize) -> Option<Entity> {
        let address = self.clients[client].address;
        let world = self.server_world();
        let mut links = world
            .iter_entities()
            .filter(EntityRef::contains::<LinkOf>)
            .filter(|link| {
                link.get::<RemoteAddress>()
                    .is_some_and(|peer| peer.0 == address)
            });
        let mut last = None;
        for link in links.by_ref() {
            if !link.contains::<Unlinked>() {
                return Some(link.id());
            }
            last = Some(link.id());
        }
        last
    }

    pub const fn frame_interval(&self) -> Duration {
        self.frame_interval
    }

    pub const fn tick_rate(&self) -> TickRate {
        self.tick_rate
    }

    /// The stepper's virtual time, which is also its network's wire time.
    pub const fn now(&self) -> Duration {
        self.now
    }

    /// The network every remote client links over, for its phases.
    pub const fn network(&self) -> &EmulatedNetwork {
        &self.network
    }

    pub fn client_tick(&self, client: usize) -> NetTick {
        self.clients[client]
            .app
            .world()
            .resource::<LocalTimeline>()
            .tick()
    }

    pub fn server_tick(&self) -> NetTick {
        self.server_world().resource::<LocalTimeline>().tick()
    }

    pub fn server(&self) -> EntityRef<'_> {
        let server = self.server.held();
        server.app.world().entity(server.entity)
    }

    pub fn server_mut(&mut self) -> EntityWorldMut<'_> {
        let server = self.server.held_mut();
        server.app.world_mut().entity_mut(server.entity)
    }

    pub fn client(&self, client: usize) -> EntityRef<'_> {
        let client = &self.clients[client];
        client.app.world().entity(client.entity)
    }

    pub fn client_mut(&mut self, client: usize) -> EntityWorldMut<'_> {
        let client = &mut self.clients[client];
        client.app.world_mut().entity_mut(client.entity)
    }

    pub fn client_of(&self, client: usize) -> EntityRef<'_> {
        self.server_world().entity(self.client_of_entity(client))
    }

    pub fn client_of_mut(&mut self, client: usize) -> EntityWorldMut<'_> {
        let client_of = self.client_of_entity(client);
        self.server_world_mut().entity_mut(client_of)
    }

    /// The emulated link of remote client `client`.
    pub fn client_link(&self, client: usize) -> EmulatedLinkId {
        self.clients[client].wire
    }
}

#[cfg(test)]
mod tests;
