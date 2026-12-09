use core::panic::AssertUnwindSafe;
use core::time::Duration;
use std::panic;

use bevy_ecs::prelude::{Entity, On, ResMut, Resource};
use bevy_ecs::relationship::RelationshipTarget;
use bevy_replicon::shared::backend::connected_client::NetworkIdMap;
use campfire_math::Num;
use campfire_net_connection::Connected;
use campfire_net_connection::Disconnected;
use campfire_net_connection::DisconnectedReason;
use campfire_net_connection::NetworkingState;
use campfire_net_core::{Instant, LinkDirection};
use campfire_net_emulator::internals::per_mille;
use campfire_net_emulator::{Phase, RateLimit, StreamSeed};
use campfire_net_link::{Link, Server, Unlink};
use campfire_net_packets::PacketSessionSetup;
use campfire_net_payload::{AppCode, OpenedPayload, PacketNumber, PayloadKind, UnlinkReason};
use campfire_net_stepper::AppId;
use campfire_net_stepper::ClientKind;
use campfire_net_stepper::StepOrder;
use campfire_net_stepper::Stepper;
use campfire_net_stepper::StepperSetup;
use campfire_net_sync::internals::input_timeline_is_synced;
use campfire_threads::Parallel;

use crate::fixtures::full_stack::FullStack;
use crate::scenario::Scenario;
use crate::scenario::faults::{Faults, GilbertLoss, Latency, Outage, Stall};
use crate::scenario::outcome::ScenarioOutcome;

/// Runs the swarm scenario of each seed and fails with every broken seed, its faults, what it
/// broke, and the command that replays it.
///
/// The seeds run in parallel, so the default run fits the test budget: a seed is
/// single-threaded and its log check is the thread's.
fn run_swarm(seeds: &[u64]) {
    let broken: Vec<String> = Parallel::map(seeds.len(), |index| {
        broken_seed(seeds[index], Scenario::run)
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}

/// What `run` of the swarm scenario of `seed` broke, or the text it panicked with, each with
/// the scenario's faults and the command that replays it; `None` when it kept every invariant.
fn broken_seed(seed: u64, run: impl FnOnce(&Scenario) -> ScenarioOutcome) -> Option<String> {
    let scenario = Scenario::swarm(seed);
    // The run's state is dropped with it, so none is seen broken.
    let failures = match panic::catch_unwind(AssertUnwindSafe(|| run(&scenario))) {
        Ok(outcome) => counted(&outcome.failures),
        Err(panic) => {
            let text = (panic.downcast_ref::<String>().map(String::as_str))
                .or_else(|| panic.downcast_ref::<&str>().copied())
                .unwrap_or("with no text");
            vec![format!("panicked: {text}")]
        }
    };
    (!failures.is_empty()).then(|| {
        format!(
            "seed {seed}, {} {:?} clients, {:?}:\n  {}\n  replay: \
             CAMPFIRE_SWARM_SEED={seed} cargo xtask test swarm",
            scenario.clients,
            scenario.kind,
            scenario.faults,
            failures.join("\n  ")
        )
    })
}

/// Each distinct failure once, with how many times it happened when more than once.
fn counted(failures: &[String]) -> Vec<String> {
    let mut counts = std::collections::BTreeMap::<&str, usize>::new();
    for failure in failures {
        *counts.entry(failure).or_default() += 1;
    }
    counts
        .into_iter()
        .map(|(failure, count)| match count {
            1 => failure.to_owned(),
            _ => format!("{failure} ({count} times)"),
        })
        .collect()
}

/// `CAMPFIRE_SWARM_SEED` replays one seed; `CAMPFIRE_SWARM_SEEDS` runs that many seeds from 0;
/// otherwise the first `count` seeds run.
fn swarm_seeds(count: u64) -> Vec<u64> {
    if let Ok(seed) = std::env::var("CAMPFIRE_SWARM_SEED") {
        return vec![seed.parse().expect("CAMPFIRE_SWARM_SEED is a u64")];
    }
    let count = std::env::var("CAMPFIRE_SWARM_SEEDS").map_or(count, |seeds| {
        seeds.parse().expect("CAMPFIRE_SWARM_SEEDS is a u64")
    });
    (0..count).collect()
}

#[test]
fn each_seed_of_the_swarm_keeps_every_invariant() {
    run_swarm(&swarm_seeds(12));
}

/// A seed's report names the seed, its faults and the line that replays it, with each failure
/// once and its count, or with the text of the panic that ended its run; a seed that broke
/// nothing has none.
#[test]
fn a_broken_seed_reports_its_failures_or_its_panic_with_its_replay_line() {
    let outcome = |failures: &[&str]| ScenarioOutcome {
        failures: failures.iter().map(|&failure| failure.to_owned()).collect(),
        digest: 0,
        dropped: 0,
    };
    assert_eq!(broken_seed(9, |_| outcome(&[])), None);
    let faults = format!("{:?}", Scenario::swarm(9).faults);
    let report = |failures: &str| {
        format!(
            "seed 9, 2 Plain clients, {faults}:\n  {failures}\n  replay: \
             CAMPFIRE_SWARM_SEED=9 cargo xtask test swarm"
        )
    };
    assert_eq!(
        broken_seed(9, |_| outcome(&["b", "a", "b"])),
        Some(report("a\n  b (2 times)"))
    );
    let asserts = |scenario: &Scenario| -> ScenarioOutcome {
        assert_eq!(scenario.seed, 8, "the scenario asserts");
        outcome(&[])
    };
    assert_eq!(
        broken_seed(9, asserts),
        Some(report(
            "panicked: assertion `left == right` failed: the scenario asserts\n  left: 9\n \
             right: 8"
        ))
    );
    let said = |_: &Scenario| -> ScenarioOutcome { panic!("a plain text") };
    assert_eq!(broken_seed(9, said), Some(report("panicked: a plain text")));
}

/// The streams of neighbouring swarm seeds share no draw. Of each seed from 0 to 15, the faults
/// and the two directions of each of two clients' links draw 64 words each, 16 × 5 × 64 = 5,120
/// in all, and no two are equal: not a link's two directions, the faults' and a client's, or a
/// seed's second client's and the next seed's first.
#[test]
fn the_streams_of_neighbouring_seeds_share_no_draw() {
    let directions = [LinkDirection::ClientToServer, LinkDirection::ServerToClient];
    let draws = Parallel::map(16, |seed| {
        let streams = Scenario::streams(u64::try_from(seed).unwrap());
        let mut faults = streams.faults.into_rng();
        let mut draws: Vec<u64> = (0..64).map(|_| faults.next_u64()).collect();
        let mut setup = StepperSetup::with_clients(ClientKind::Plain, 2);
        setup.seed = streams.stepper;
        let stepper = Stepper::new(FullStack, setup);
        for client in 0..2 {
            let link = stepper.client_link(client);
            for direction in directions {
                draws.extend(stepper.network().next_draws(link, direction, 64));
            }
        }
        draws
    });
    let all: Vec<u64> = draws.into_iter().flatten().collect();
    let distinct: std::collections::BTreeSet<u64> = all.iter().copied().collect();
    assert_eq!([all.len(), distinct.len()], [5120, 5120]);
}

/// The least and the most of `values`.
fn ends<T: Ord + Copy>(values: impl Iterator<Item = T>) -> [T; 2] {
    let values: Vec<T> = values.collect();
    [*values.iter().min().unwrap(), *values.iter().max().unwrap()]
}

/// The ranges a seed draws an MTU, a drift and a stall from, by the least and the most of each
/// over 16,384 seeds: a plain link's MTU from 576 and a sealed one's from the 1,200 bytes its
/// handshake pads to, both to 1,500; a drift within 1,000 ppm either way; a stall of 100 ms to
/// 799 ms that starts 200 ms to 1,199 ms in, of the server or of the first client.
#[test]
fn a_seed_draws_an_mtu_a_drift_and_a_stall_within_their_ranges() {
    let faults =
        |kind| (0..1 << 14).map(move |seed| Faults::from_seed(StreamSeed::new(seed), kind));
    let mtus = |kind| ends(faults(kind).filter_map(|faults| faults.mtu));
    assert_eq!(mtus(ClientKind::Plain), [576, 1500]);
    assert_eq!(mtus(ClientKind::Udp), [1200, 1500]);
    let plain = || faults(ClientKind::Plain);
    assert_eq!(
        ends(plain().filter_map(|faults| faults.drift_ppm)),
        [-1000, 1000]
    );
    let stalls = || plain().filter_map(|faults| faults.stall);
    let millis = Duration::from_millis;
    assert_eq!(
        ends(stalls().map(|stall| stall.start)),
        [millis(200), millis(1199)]
    );
    assert_eq!(
        ends(stalls().map(|stall| stall.length)),
        [millis(100), millis(799)]
    );
    let stalled = |app| stalls().filter(|stall| stall.app == app).count();
    assert_eq!(
        stalled(AppId::Server) + stalled(AppId::Client(0)),
        stalls().count()
    );
    assert_ne!(stalled(AppId::Server), 0);
    assert_ne!(stalled(AppId::Client(0)), 0);
}

/// Every fault at once, so the canary and the error check see them all fire.
fn every_fault() -> Faults {
    Faults {
        latency: Some(Latency {
            latency: Duration::from_millis(80),
            jitter: Duration::from_millis(15),
        }),
        loss: Some(GilbertLoss {
            mean: per_mille(50),
            burst: Num::int(3),
        }),
        duplicate: Some(per_mille(20)),
        reorder: Some(per_mille(50)),
        rate: Some(RateLimit::new(100_000, 100_000)),
        outage: Some(Outage {
            start: Duration::from_millis(500),
            length: Duration::from_millis(400),
            direction: None,
        }),
        mtu: Some(1200),
        drift_ppm: Some(1000),
        stall: Some(Stall {
            start: Duration::from_millis(1500),
            length: Duration::from_millis(300),
            app: AppId::Client(0),
        }),
    }
}

/// Two runs of one seed under every fault, in a plain packet session and in a sealed one, keep
/// every invariant and repeat each other's digest: the sealed bytes differ by TLS's key shares,
/// which TLS draws from the OS, and nothing of what the digest reads.
#[test]
fn one_seed_repeats_exactly_under_every_fault() {
    let scenarios = [ClientKind::Plain, ClientKind::Udp].map(|kind| Scenario {
        faults: every_fault(),
        kind,
        ..Scenario::swarm(7)
    });
    // The runs share no state, so they run in parallel, and the digests compare runs on
    // different threads too.
    let mut runs =
        Parallel::map(2 * scenarios.len(), |index| scenarios[index / 2].run()).into_iter();
    let runs = scenarios
        .each_ref()
        .map(|_| [(); 2].map(|()| runs.next().unwrap()));
    for (scenario, [first, second]) in scenarios.iter().zip(runs) {
        let kind = scenario.kind;
        assert!(first.failures.is_empty(), "{kind:?}: {:#?}", first.failures);
        assert!(first.dropped > 0, "{kind:?}: the faults dropped packets");
        assert_eq!(
            first.digest, second.digest,
            "{kind:?}: two runs of one seed differ"
        );
    }
}

/// The outage logs no warning or error, which the stepper's log check holds it to.
#[test]
fn a_full_outage_times_out_and_the_client_connects_again_over_a_new_link() {
    let mut setup = StepperSetup::single();
    setup.packet_session =
        PacketSessionSetup::new(Duration::from_millis(250), Duration::from_secs(1));
    let mut stepper = Stepper::new(FullStack, setup);
    let link = stepper.client_link(0);
    let old_client_of = stepper.client_of_entity(0);
    let start = Instant::from_elapsed(stepper.now());
    for direction in [LinkDirection::ClientToServer, LinkDirection::ServerToClient] {
        stepper
            .network()
            .add_phase(link, direction, Phase::outage(start));
    }
    // Nothing arrives after `start`: the silence passes the packet session's 1 s timeout on the
    // first frame after 1 s.
    stepper.run_for(Duration::from_millis(1100), StepOrder::ClientsFirst);
    assert_eq!(
        stepper
            .client(0)
            .get::<Disconnected>()
            .map(|disconnected| &disconnected.reason),
        Some(&DisconnectedReason::LinkFailed(UnlinkReason::TimedOut))
    );

    // The server despawned its link to the client, so that neither its server's links nor
    // `peer_map` hold it: a reconnect is a new link.
    let world = stepper.server_world();
    assert!(world.get_entity(old_client_of).is_err());
    assert!(
        world
            .get::<Server>(stepper.server_entity())
            .unwrap()
            .collection()
            .is_empty()
    );
    assert!(
        world
            .resource::<NetworkingState>()
            .peer_map
            .values()
            .all(|&entity| entity != old_client_of)
    );
    assert!(world.resource::<NetworkIdMap>().is_empty());

    stepper.reconnect(0);
    stepper.run_for(Duration::from_secs(2), StepOrder::ClientsFirst);
    assert!(stepper.client(0).contains::<Connected>());
    assert!(stepper.client_of(0).contains::<Connected>());
    assert!(input_timeline_is_synced(stepper.client_world(0)));
}

/// The reasons each `Unlink` of an app gave, in order.
#[derive(Resource, Debug, Default)]
struct Unlinks(Vec<(Entity, UnlinkReason)>);

/// A peer that sends a packet no honest peer sends, here one of the fourth payload kind, is
/// unlinked as a protocol violation, without an `error!`, and the client sees the server close
/// its packet session and disconnects.
#[test]
fn a_protocol_violation_unlinks_the_peer() {
    let mut stepper = Stepper::new(FullStack, StepperSetup::single());
    stepper.server_app_mut().init_resource::<Unlinks>();
    stepper.server_app_mut().add_observer(
        |unlink: On<'_, '_, Unlink>, mut unlinks: ResMut<'_, Unlinks>| {
            unlinks.0.push((unlink.entity, unlink.reason));
        },
    );
    let client_of = stepper.client_of_entity(0);
    stepper
        .client_of_mut(0)
        .get_mut::<Link>()
        .unwrap()
        .packet_session
        .push_opened(OpenedPayload {
            number: PacketNumber(u64::MAX),
            kind: PayloadKind::new(3),
            payload: (&[0xff_u8; 32][..]).into(),
        });
    stepper.frame_step(1);

    let world = stepper.server_world();
    assert_eq!(
        world.resource::<Unlinks>().0,
        [(client_of, UnlinkReason::ProtocolViolation)]
    );
    assert!(world.get_entity(client_of).is_err());
    stepper.run_for(Duration::from_millis(200), StepOrder::ClientsFirst);
    assert_eq!(
        stepper
            .client(0)
            .get::<Disconnected>()
            .map(|disconnected| disconnected.reason),
        Some(DisconnectedReason::LinkFailed(UnlinkReason::ClosedByPeer(
            AppCode::ENDED
        )))
    );
}
