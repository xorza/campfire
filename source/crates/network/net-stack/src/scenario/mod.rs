//! Seeded network scenarios and the invariants every run must keep (11-net-stack/testing.md,
//! Invariants, not traces).
//!
//! A scenario connects and syncs its clients on a perfect link, then runs a workload under its
//! faults: numbered messages on every channel mode both ways, some of them long, and replicated
//! entities spawned, updated and despawned, one of them predicted and one interpolated. At the
//! heal the network turns perfect and the workload goes on for a tail, so each channel shows it
//! still delivers; after the drain, the run checks each channel's guarantee, the replicated
//! state, the connection and the sync, and that it logged no warning or error but the rollbacks
//! a client refused before it settled.

pub(crate) mod faults;
pub(crate) mod guarantee;
pub(crate) mod message_log;
pub(crate) mod outcome;
pub(crate) mod replication_workload;
pub(crate) mod wire_cost;

use bevy::prelude::*;
use campfire_log::internals::{LogCheck, Scoped};
use campfire_net_connection::Connected;
use campfire_net_core::LinkDirection;
use campfire_net_emulator::StreamSeed;
use campfire_net_prediction::RollbackRefused;
use campfire_net_stepper::AppId;
use campfire_net_stepper::ClientKind;
use campfire_net_stepper::StepOrder;
use campfire_net_stepper::Stepper;
use campfire_net_stepper::StepperSetup;
use campfire_net_sync::internals::input_timeline_is_synced;
use campfire_net_transport::Transport;
use core::hash::{Hash, Hasher};
use core::time::Duration;
use std::collections::BTreeMap;
use std::hash::DefaultHasher;

use crate::fixtures::full_stack::FullStack;
use crate::scenario::faults::Faults;
use crate::scenario::message_log::MessageLog;
use crate::scenario::outcome::ScenarioOutcome;
use crate::scenario::replication_workload::ReplicationWorkload;

/// The end of a run's drain, in which it logs no warning at all.
const SETTLED: Duration = Duration::from_secs(1);

const DIRECTIONS: [LinkDirection; 2] =
    [LinkDirection::ClientToServer, LinkDirection::ServerToClient];

/// One seeded run: its clients and their packet session, its faults, how long they hold, how
/// long the workload goes on over the healed network, and how long that network then gets to
/// deliver what is still owed (11-net-stack/testing.md, Deterministic simulation from one seed).
#[derive(Debug, Clone)]
pub(crate) struct Scenario {
    pub(crate) seed: u64,
    pub(crate) clients: usize,
    /// A plain packet session or a sealed one of the UDP protocol, for every client.
    pub(crate) kind: ClientKind,
    pub(crate) faults: Faults,
    pub(crate) faulty: Duration,
    pub(crate) tail: Duration,
    pub(crate) drain: Duration,
}

impl Scenario {
    /// The swarm's scenario of `seed`: one or two clients, plain or sealed, and faults the seed
    /// picks (11-net-stack/testing.md, Swarm runs leave features out).
    pub(crate) fn swarm(seed: u64) -> Self {
        let kind = if (seed / 2).is_multiple_of(2) {
            ClientKind::Plain
        } else {
            ClientKind::Udp
        };
        Self {
            seed,
            clients: 1 + usize::try_from(seed % 2).unwrap(),
            kind,
            faults: Faults::from_seed(Self::streams(seed).faults, kind),
            faulty: Duration::from_secs(3),
            tail: Duration::from_millis(500),
            drain: Duration::from_secs(4),
        }
    }

    /// The streams of the run of `seed`, each split from the run's one root, so the faults draw
    /// apart from every link and endpoint of the stepper (11-net-stack/testing.md, A stream's
    /// seed is drawn from its parent's, and a seed is spent once).
    fn streams(seed: u64) -> RunStreams {
        let mut root = StreamSeed::new(seed);
        RunStreams {
            faults: root.split(),
            stepper: root,
        }
    }

    /// The run's outcome, each warning or error it logged a failure of it, but the rollbacks a
    /// client refuses before the last second of the drain: under the faults its tick may run
    /// further ahead of what the server confirms than the rollback window, as at a latency
    /// near the window's length or across a stall, and its timeline slews back after the heal
    /// (11-net-stack/replication.md, A rollback is made inside its window). One refused in the
    /// last second is a client that never came back inside its window.
    pub(crate) fn run(&self) -> ScenarioOutcome {
        let Scoped {
            value: stepper,
            check: unsettled,
        } = LogCheck::scoped(|| self.run_to_settled());
        drop(unsettled.take::<RollbackRefused>());
        let Scoped {
            value: mut outcome,
            check: settled,
        } = LogCheck::scoped(move || {
            let mut stepper = stepper;
            stepper.run_for(SETTLED, StepOrder::ClientsFirst);
            self.check(&mut stepper)
        });
        let logged = unsettled.untaken().into_iter().chain(settled.untaken());
        outcome
            .failures
            .extend(logged.map(|line| format!("logged {line}")));
        outcome
    }

    /// Runs the workload under the faults, over the tail and through the drain, but its last
    /// second.
    fn run_to_settled(&self) -> Stepper<FullStack> {
        let mut setup = StepperSetup::with_clients(self.kind, self.clients);
        setup.seed = Self::streams(self.seed).stepper;
        setup.link.mtu = self.faults.mtu;
        let mut stepper = Stepper::new(FullStack, setup);
        self.start_workload(&mut stepper);

        let start = stepper.now();
        let heal = start + self.faulty;
        for client in 0..self.clients {
            let link = stepper.client_link(client);
            for direction in DIRECTIONS {
                for phase in self.faults.phases(direction, start, heal) {
                    stepper.network().add_phase(link, direction, phase);
                }
            }
        }
        let drift_ppm = self.faults.drift_ppm.unwrap_or(0);
        stepper.set_clock_drift(AppId::Client(0), drift_ppm);
        let mut faulty = self.faulty;
        if let Some(stall) = self.faults.stall {
            stepper.run_for(stall.start, StepOrder::ClientsFirst);
            stepper.stall(stall.app, stall.length);
            faulty -= stall.start;
        }
        stepper.run_for(faulty, StepOrder::ClientsFirst);
        stepper.set_clock_drift(AppId::Client(0), 0);
        self.each_log(&mut stepper, MessageLog::heal);
        stepper.run_for(self.tail, StepOrder::ClientsFirst);
        self.stop_workload(&mut stepper);
        stepper.run_for(self.drain - SETTLED, StepOrder::ClientsFirst);
        stepper
    }

    fn start_workload(&self, stepper: &mut Stepper<FullStack>) {
        for client in 0..self.clients {
            let entity = stepper.client_entity(client);
            let app = stepper.client_app_mut(client);
            app.add_systems(Update, (MessageLog::receive, MessageLog::send).chain());
            app.world_mut()
                .entity_mut(entity)
                .insert(MessageLog::started());
            // A stepper that is ready holds each client's link.
            let client_of = stepper.client_of_entity(client);
            stepper
                .server_world_mut()
                .entity_mut(client_of)
                .insert(MessageLog::started());
        }
        stepper.server_app_mut().add_systems(
            Update,
            (
                MessageLog::receive,
                MessageLog::send,
                ReplicationWorkload::step,
            )
                .chain(),
        );
        stepper
            .server_app_mut()
            .insert_resource(ReplicationWorkload::running());
    }

    fn stop_workload(&self, stepper: &mut Stepper<FullStack>) {
        self.each_log(stepper, |log| log.sending = false);
        stepper
            .server_world_mut()
            .resource_mut::<ReplicationWorkload>()
            .running = false;
    }

    /// Gives `edit` the log of each end of each client's link that still holds one: the faults
    /// may have ended a link, which the run's check then reports.
    fn each_log(&self, stepper: &mut Stepper<FullStack>, edit: impl Fn(&mut MessageLog)) {
        for client in 0..self.clients {
            let entity = stepper.client_entity(client);
            let world = stepper.client_world_mut(client);
            if let Some(mut log) = world.get_mut::<MessageLog>(entity) {
                edit(&mut log);
            }
            let Some(client_of) = stepper.try_client_of_entity(client) else {
                continue;
            };
            let server = stepper.server_world_mut();
            if let Some(mut log) = server.get_mut::<MessageLog>(client_of) {
                edit(&mut log);
            }
        }
    }

    /// The log the server's link to `client` holds, or what the faults did to it, a failure of
    /// the run: a link that ended holds none, and neither does one that came after it.
    fn server_log(stepper: &Stepper<FullStack>, client: usize) -> Result<&MessageLog, String> {
        let link = stepper
            .try_client_of_entity(client)
            .ok_or_else(|| format!("the server holds no link to client {client}"))?;
        stepper
            .server_world()
            .get::<MessageLog>(link)
            .ok_or_else(|| format!("the server's link to client {client} is not the run's first"))
    }

    /// The transport of the end of `client`'s link that sends in `direction`, where the end
    /// holds one: an end that unlinked holds none.
    fn transport(
        stepper: &Stepper<FullStack>,
        client: usize,
        direction: LinkDirection,
    ) -> Option<&Transport> {
        match direction {
            LinkDirection::ClientToServer => stepper.client(client).get::<Transport>(),
            LinkDirection::ServerToClient => {
                let link = stepper.try_client_of_entity(client)?;
                stepper.server_world().get::<Transport>(link)
            }
        }
    }

    fn check(&self, stepper: &mut Stepper<FullStack>) -> ScenarioOutcome {
        let mut failures = Vec::new();
        self.check_backlogs(stepper, &mut failures);
        let mut digest = DefaultHasher::new();
        let mut dropped = 0;
        let server_state = ReplicationWorkload::server_state(stepper.server_world_mut());
        hash_state(&server_state, &mut digest);
        for client in 0..self.clients {
            let label = format!("client {client}");
            if !stepper.client(client).contains::<Connected>() {
                failures.push(format!("{label} is not connected after the heal"));
            }
            if !input_timeline_is_synced(stepper.client_world(client)) {
                failures.push(format!("{label} is not synced after the heal"));
            }
            let client_log = stepper
                .client(client)
                .get::<MessageLog>()
                .expect("a client's entity keeps the log the workload gave it");
            client_log.received.hash(&mut digest);
            match Self::server_log(stepper, client) {
                Ok(server_log) => {
                    client_log.check_sent_to(
                        server_log,
                        &mut failures,
                        &format!("{label} to server"),
                    );
                    server_log.check_sent_to(
                        client_log,
                        &mut failures,
                        &format!("server to {label}"),
                    );
                    server_log.received.hash(&mut digest);
                }
                Err(failure) => failures.push(failure),
            }
            let client_state = ReplicationWorkload::client_state(stepper.client_world_mut(client));
            if client_state != server_state {
                failures.push(format!(
                    "{label} replicated {client_state:?}, the server holds {server_state:?}"
                ));
            }
            stepper.client_tick(client).get().hash(&mut digest);
            let link = stepper.client_link(client);
            for direction in DIRECTIONS {
                let counts = stepper.network().counts(link, direction);
                counts.hash(&mut digest);
                dropped += counts.dropped;
            }
        }
        stepper.server_tick().get().hash(&mut digest);
        ScenarioOutcome {
            failures,
            digest: digest.finish(),
            dropped,
        }
    }

    /// On the healed network, every reliable message pending at the drain's end is acknowledged
    /// within two more frames, no fragmented message is partial, and no more packets wait for
    /// their fate than those frames sent: a backlog that outlives them leaks. Two frames, as a
    /// stall leaves the ends' frames apart: the peer hears the message in the first, where its
    /// last frame fell before the sender's, and the sender hears of it in the second.
    fn check_backlogs(&self, stepper: &mut Stepper<FullStack>, failures: &mut Vec<String>) {
        // What each end's transport owes and the packets it gave its packet session, as the
        // packet session sends packets of its own.
        let before = |stepper: &Stepper<FullStack>, client, direction| {
            Self::transport(stepper, client, direction).map(|transport| {
                (
                    transport.channels().pending_reliable(),
                    transport.channels().counts().sent_packets,
                )
            })
        };
        let ends: Vec<_> = (0..self.clients)
            .flat_map(|client| DIRECTIONS.map(|direction| (client, direction)))
            .map(|(client, direction)| (client, direction, before(stepper, client, direction)))
            .collect();
        stepper.frame_step(2);
        for (client, direction, before) in ends {
            let label = match direction {
                LinkDirection::ClientToServer => format!("client {client}"),
                LinkDirection::ServerToClient => format!("the server's link to client {client}"),
            };
            let transport = Self::transport(stepper, client, direction);
            let (Some((owed, sent_before)), Some(transport)) = (before, transport) else {
                failures.push(format!("{label} holds no transport after the drain"));
                continue;
            };
            let still = transport.channels().pending_reliable();
            let stale: Vec<_> = owed
                .iter()
                .filter(|message| still.contains(message))
                .collect();
            if !stale.is_empty() {
                failures.push(format!(
                    "{label} still owes {stale:?} two frames after the drain"
                ));
            }
            let backlog = transport.channels().backlog();
            let frame_sent = transport.channels().counts().sent_packets - sent_before;
            let frame_sent = usize::try_from(frame_sent).unwrap();
            if backlog.partial_fragments != 0 || backlog.tracked_packet_acks > frame_sent {
                failures.push(format!(
                    "{label} waits for {backlog:?} after two frames that sent {frame_sent} packets"
                ));
            }
        }
    }
}

/// The seeds of a run's streams: its faults', and the root of its stepper's.
#[derive(Debug)]
struct RunStreams {
    faults: StreamSeed,
    stepper: StreamSeed,
}

fn hash_state(state: &BTreeMap<String, f32>, digest: &mut DefaultHasher) {
    for (name, value) in state {
        name.hash(digest);
        value.to_bits().hash(digest);
    }
}

mod tests;
