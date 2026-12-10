use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Res, ResMut};
use tracing::warn;

use super::*;
use crate::connection_layer::ConnectionLayer;

#[test]
fn a_run_for_of_equal_intervals_repeats_the_frame_step() {
    let mut lockstep = Stepper::new(ConnectionLayer, StepperSetup::single());
    let mut scheduled = Stepper::new(ConnectionLayer, StepperSetup::single());
    lockstep.frame_step(100);
    scheduled.run_for(lockstep.frame_interval() * 100, StepOrder::ClientsFirst);
    assert_eq!(scheduled.now(), lockstep.now());
    assert_eq!(scheduled.server_tick(), lockstep.server_tick());
    assert_eq!(scheduled.client_tick(0), lockstep.client_tick(0));
}

/// Both orders run every app once a step. A client stalled for 30 ms runs no frame at 10 and
/// 20 ms; its clock went on, so its frame at 30 ms runs the three ticks it missed.
#[test]
fn a_step_runs_each_app_once_unless_stalled() {
    let mut stepper = Stepper::new(ConnectionLayer, StepperSetup::single());
    let (client, server) = (stepper.client_tick(0), stepper.server_tick());
    stepper.step(2, stepper.tick_rate().period(), StepOrder::ServerFirst);
    stepper.step(1, stepper.tick_rate().period(), StepOrder::ClientsFirst);
    assert_eq!(stepper.client_tick(0), client + 3);
    assert_eq!(stepper.server_tick(), server + 3);

    stepper.stall(AppId::Client(0), Duration::from_millis(30));
    stepper.frame_step(2);
    assert_eq!(
        stepper.client_tick(0),
        client + 3,
        "a stalled client runs no frame"
    );
    assert_eq!(stepper.server_tick(), server + 5);
    stepper.frame_step(1);
    assert_eq!(stepper.client_tick(0), client + 6);
}

/// Client 1 disconnects through its stack: its own entity is disconnected, the server despawns its
/// link to it, and client 0 stays connected at its index.
#[test]
fn a_client_disconnects_through_the_stack() {
    let mut stepper = Stepper::new(
        ConnectionLayer,
        StepperSetup::with_clients(ClientKind::Plain, 2),
    );
    let link = stepper.client_of_entity(1);
    stepper.disconnect(1);
    assert!(stepper.client(1).contains::<Disconnected>());
    assert!(stepper.server_world().get_entity(link).is_err());
    assert!(stepper.client(0).contains::<Connected>());
    assert!(stepper.client_of(0).contains::<Connected>());
}

/// A layer no client is ready with.
#[derive(Debug, Clone, Copy)]
struct NeverReady;

impl StackLayer for NeverReady {
    fn shared(&self, _: &mut App, _: TickRate) {}

    fn client(&self, _: &mut App, _: usize) {}

    fn server(&self, _: &mut App) {}

    fn protocol(&self, _: &mut App) {}

    fn is_ready(&self, _: &World) -> bool {
        false
    }
}

/// `init` that can not finish names the client and its state, instead of returning as if it
/// had, after the frames its setup gives it.
#[test]
#[should_panic(expected = "client 0 is connected but not ready after 7 frames")]
fn init_names_the_client_it_waits_for() {
    let setup = StepperSetup {
        ready_frames: 7,
        ..StepperSetup::single()
    };
    Stepper::new((ConnectionLayer, NeverReady), setup);
}

/// `step_until` steps no frame once its condition holds, and a frame at a time until it does;
/// one that never holds panics with what it waited for.
#[test]
#[should_panic(expected = "the client's tick 4 more: not after 3 frames")]
fn step_until_steps_until_its_condition_or_names_it() {
    let mut stepper = Stepper::new(ConnectionLayer, StepperSetup::single());
    let (now, start) = (stepper.now(), stepper.client_tick(0));
    stepper.step_until(3, "nothing", |_| true);
    assert_eq!(stepper.now(), now);
    stepper.step_until(3, "the client's tick 3 more", |stepper| {
        stepper.client_tick(0) == start + 3
    });
    assert_eq!(stepper.now(), now + stepper.tick_rate().period() * 3);
    stepper.step_until(3, "the client's tick 4 more", |stepper| {
        stepper.client_tick(0) == start + 7
    });
}

/// A ready stepper has run its server's first frame with no client to wait for: one step of a
/// tick period, whose frame runs the server's first tick.
#[test]
fn a_ready_stepper_of_no_client_has_stepped_its_server() {
    let stepper = Stepper::new(ConnectionLayer, StepperSetup::with_plain_clients(0));
    assert_eq!(stepper.now(), stepper.tick_rate().period());
    assert_eq!(stepper.server_tick(), NetTick::new(1));
}

/// A deferred stepper leaves its client unconnected until `init`.
#[test]
fn a_deferred_stepper_connects_on_init() {
    let mut setup = StepperSetup::single();
    setup.init = Init::Deferred;
    let mut stepper = Stepper::new(ConnectionLayer, setup);
    assert!(!stepper.client(0).contains::<Connected>());
    stepper.init();
    assert!(stepper.client(0).contains::<Connected>());
}

/// `frame` runs one app's next frame alone: the client's moves the time one interval on and runs
/// one tick of it, the server running none; then the server's, due at that time, runs its tick and
/// moves no time.
#[test]
fn a_frame_runs_one_app_alone_at_its_next_frame() {
    let mut stepper = Stepper::new(ConnectionLayer, StepperSetup::single());
    let (now, client, server) = (stepper.now(), stepper.client_tick(0), stepper.server_tick());
    let interval = stepper.frame_interval();
    let state = |stepper: &Stepper<ConnectionLayer>| {
        (stepper.now(), stepper.client_tick(0), stepper.server_tick())
    };
    stepper.frame(AppId::Client(0));
    assert_eq!(state(&stepper), (now + interval, client + 1, server));
    stepper.frame(AppId::Server);
    assert_eq!(state(&stepper), (now + interval, client + 1, server + 1));
}

/// The apps a frame of `run_for` ran, in the order they ran.
#[derive(Resource, Debug)]
struct Ran {
    app: AppId,
    order: Arc<Mutex<Vec<AppId>>>,
}

impl Ran {
    fn record(ran: Res<'_, Self>) {
        ran.order.lock().unwrap().push(ran.app);
    }
}

/// The frames of `run_for` that fall together run in its order of ties: of a server and a client
/// of one interval, the client's first or the server's.
#[test]
fn run_for_runs_the_frames_that_fall_together_in_its_order() {
    let cases = [
        (StepOrder::ClientsFirst, [AppId::Client(0), AppId::Server]),
        (StepOrder::ServerFirst, [AppId::Server, AppId::Client(0)]),
    ];
    for (ties, ran) in cases {
        let mut stepper = Stepper::new(ConnectionLayer, StepperSetup::single());
        let order = Arc::new(Mutex::new(Vec::new()));
        for app in [AppId::Server, AppId::Client(0)] {
            let app_of = match app {
                AppId::Server => stepper.server_app_mut(),
                AppId::Client(client) => stepper.client_app_mut(client),
            };
            let order = Arc::clone(&order);
            app_of.insert_resource(Ran { app, order });
            app_of.add_systems(Update, Ran::record);
        }
        stepper.run_for(stepper.frame_interval(), ties);
        assert_eq!(*order.lock().unwrap(), ran, "{ties:?}");
    }
}

/// A mark that a test's run put in a world.
#[derive(Resource, Debug)]
struct Marked;

/// Whether a system of the server's `FixedUpdate` saw the mark.
#[derive(Resource, Debug, Default)]
struct SawMark(bool);

impl SawMark {
    fn look(marked: Option<Res<'_, Marked>>, mut saw: ResMut<'_, Self>) {
        saw.0 |= marked.is_some();
    }
}

/// A stopped server runs no frame while its client runs on; a restarted one holds what `prepare`
/// put in it, and takes its client again, which connects through its new link. A run in the
/// server's fixed tick goes before its `FixedUpdate`, whose systems of that very tick see it.
#[test]
fn a_restarted_server_takes_its_client_again_and_a_fixed_run_comes_before_the_tick() {
    let mut stepper = Stepper::new(ConnectionLayer, StepperSetup::single());
    stepper.disconnect(0);
    stepper.stop_server();
    let client = stepper.client_tick(0);
    stepper.frame_step(2);
    assert_eq!(stepper.client_tick(0), client + 2);

    stepper.restart_server(|world| world.insert_resource(Marked));
    assert!(stepper.server_world().contains_resource::<Marked>());
    stepper.connect_client(0);
    stepper.step_until(50, "the client connects again", |stepper| {
        stepper.client(0).contains::<Connected>()
    });
    assert!(stepper.client_of(0).contains::<Connected>());

    let world = stepper.server_world_mut();
    world.remove_resource::<Marked>();
    world.init_resource::<SawMark>();
    stepper
        .server_app_mut()
        .add_systems(FixedUpdate, SawMark::look);
    stepper.server_fixed_update(|world| world.insert_resource(Marked));
    stepper.frame_step(1);
    assert!(stepper.server_world().resource::<SawMark>().0);
}

fn warn_each_frame() {
    warn!("a test app's warning");
}

/// A warning an app logs fails its test as the stepper drops, as no test took it.
#[test]
#[should_panic(expected = "the test logged events at Warn or Error that it did not take")]
fn an_untaken_warning_of_an_app_fails_as_the_stepper_drops() {
    let mut stepper = Stepper::new(ConnectionLayer, StepperSetup::single());
    stepper
        .server_app_mut()
        .add_systems(Update, warn_each_frame);
    stepper.frame_step(1);
}

/// A stopped server holds no app, so an accessor of it panics instead of answering from an empty
/// one.
#[test]
#[should_panic(expected = "the server is stopped")]
fn a_stopped_server_answers_no_accessor() {
    let mut stepper = Stepper::new(ConnectionLayer, StepperSetup::with_plain_clients(0));
    stepper.stop_server();
    stepper.server_world();
}
