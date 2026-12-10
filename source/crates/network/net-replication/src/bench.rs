//! The crate's criterion cases, which `benches/net-replication.rs` runs.
//!
//! `integration/replication/<send or receive>_<insert or update>_…`: the server's or the client's
//! update for a frame that replicates `ENTITIES` entities, each timed alone, their throughput the
//! entities. A case named `…_rooms_…` deals the entities over a room for each client and gives
//! each a prediction target, so it times what this crate adds to Replicon: the filters and the
//! marker of a predicted entity.
use core::time::Duration;
use std::time::Instant;

use bevy_ecs::query::With;
use bevy_replicon::prelude::Remote;
use campfire_measure::{Kind, Scale};
use campfire_net_connection::NetworkTarget;
use campfire_net_stepper::Stepper;
use campfire_net_stepper::StepperSetup;
use criterion::Criterion;

use crate::fixtures::protocol::CompSimple;
use crate::fixtures::replication_layer::ReplicationStack;
use crate::fixtures::steps::PROPAGATION_FRAMES;
use crate::predicted::Predicted;
use crate::replication_target::PredictionTarget;
use crate::replication_target::Replicate;
use crate::room_allocator::RoomAllocator;
use crate::room_id::RoomId;
use crate::rooms::Rooms;

const ENTITIES: usize = 1000;
const CLIENTS: [usize; 6] = [0, 1, 2, 4, 8, 16];
const ROOM_CLIENTS: usize = 4;

/// The app whose update a case times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Server,
    Client,
}

/// What the timed frame replicates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    /// The entities' spawn.
    Insert,
    /// A change to every entity's component, after the spawn reached the client.
    Update,
}

/// Who receives the entities.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Audience {
    /// Each client receives every entity.
    All,
    /// Each client is alone in a room, and the entities are dealt over the rooms in turn, each
    /// with a prediction target: a client receives those of its room, as predicted ones.
    Rooms,
}

/// One timed update.
#[derive(Clone, Copy, Debug)]
struct Case {
    clients: usize,
    change: Change,
    side: Side,
    audience: Audience,
}

/// Runs each case of the crate whose id criterion's filter takes.
pub fn run(criterion: &mut Criterion) {
    campfire_measure::without_logs(criterion, updates);
}

fn updates(criterion: &mut Criterion) {
    let mut group = Kind::Integration.group(criterion, "replication", Scale::Frame);
    group.throughput(campfire_measure::elements(ENTITIES));
    for clients in CLIENTS {
        let case = Case {
            clients,
            change: Change::Insert,
            side: Side::Server,
            audience: Audience::All,
        };
        group.bench_function(
            campfire_measure::case("send_insert", clients, "client"),
            |bencher| bencher.iter_custom(|iters| case.time(iters)),
        );
    }
    let cases = [
        ("send_update", Change::Update, Side::Server),
        ("receive_insert", Change::Insert, Side::Client),
        ("receive_update", Change::Update, Side::Client),
    ];
    for (name, change, side) in cases {
        let case = Case {
            clients: 1,
            change,
            side,
            audience: Audience::All,
        };
        group.bench_function(campfire_measure::case(name, 1, "client"), |bencher| {
            bencher.iter_custom(|iters| case.time(iters));
        });
    }
    for (name, case) in Case::ROOMS {
        group.bench_function(
            campfire_measure::case(name, ROOM_CLIENTS, "client"),
            |bencher| bencher.iter_custom(|iters| case.time(iters)),
        );
    }
    group.finish();
}

impl Case {
    /// The cases of `Audience::Rooms`, by their names.
    const ROOMS: [(&'static str, Self); 3] = [
        (
            "send_insert_rooms",
            Self::rooms(Change::Insert, Side::Server),
        ),
        (
            "send_update_rooms",
            Self::rooms(Change::Update, Side::Server),
        ),
        (
            "receive_insert_rooms",
            Self::rooms(Change::Insert, Side::Client),
        ),
    ];

    const fn rooms(change: Change, side: Side) -> Self {
        Self {
            clients: ROOM_CLIENTS,
            change,
            side,
            audience: Audience::Rooms,
        }
    }

    /// Spawns the case's entities on the server, each with the value `spawned`.
    fn spawn(self, stepper: &mut Stepper<ReplicationStack>, spawned: f32) {
        let replicated = (
            CompSimple(spawned),
            Replicate::to_clients(NetworkTarget::All),
        );
        match self.audience {
            Audience::All => {
                let world = stepper.server_world_mut();
                world.spawn_batch(vec![replicated; ENTITIES]);
            }
            Audience::Rooms => {
                let rooms: Vec<RoomId> = (0..self.clients)
                    .map(|client| {
                        let link = stepper.client_of_entity(client);
                        let world = stepper.server_world_mut();
                        let room = world.resource_mut::<RoomAllocator>().allocate();
                        world.entity_mut(link).insert(Rooms::single(room));
                        room
                    })
                    .collect();
                let entities: Vec<_> = (0..ENTITIES)
                    .map(|entity| {
                        (
                            replicated.clone(),
                            PredictionTarget::to_clients(NetworkTarget::All),
                            Rooms::single(rooms[entity % rooms.len()]),
                        )
                    })
                    .collect();
                stepper.server_world_mut().spawn_batch(entities);
            }
        }
    }

    /// The entities `client` receives, and how many of them as predicted ones.
    fn due(self, client: usize) -> Received {
        match self.audience {
            Audience::All => Received {
                entities: ENTITIES,
                predicted: 0,
            },
            Audience::Rooms => {
                let entities =
                    ENTITIES / self.clients + usize::from(client < ENTITIES % self.clients);
                Received {
                    entities,
                    predicted: entities,
                }
            }
        }
    }

    /// The total time of `iters` timed updates, each on a fresh stepper.
    fn time(self, iters: u64) -> Duration {
        let mut elapsed = Duration::ZERO;
        for _ in 0..iters {
            let mut stepper = Stepper::new(
                ReplicationStack::default(),
                StepperSetup::with_plain_clients(self.clients),
            );
            let spawned = match self.change {
                Change::Insert => 0.0,
                Change::Update => 1.0,
            };
            self.spawn(&mut stepper, spawned);
            if self.change == Change::Update {
                stepper.frame_step(PROPAGATION_FRAMES);
                let world = stepper.server_world_mut();
                for mut component in world
                    .query_filtered::<&mut CompSimple, With<Replicate>>()
                    .iter_mut(world)
                {
                    component.0 = 0.0;
                }
            }
            stepper.advance_time(stepper.frame_interval());
            let start = Instant::now();
            stepper.server_app_mut().update();
            if self.side == Side::Server {
                elapsed += start.elapsed();
            }
            for client in 0..stepper.client_count() {
                let client_app = stepper.client_app_mut(client);
                let start = Instant::now();
                client_app.update();
                if self.side == Side::Client {
                    elapsed += start.elapsed();
                }
                let world = client_app.world_mut();
                let received = Received {
                    entities: world
                        .query_filtered::<&CompSimple, With<Remote>>()
                        .iter(world)
                        .filter(|component| component.0 == 0.0)
                        .count(),
                    predicted: world
                        .query_filtered::<(), (With<Remote>, With<Predicted>)>()
                        .iter(world)
                        .count(),
                };
                assert_eq!(
                    received,
                    self.due(client),
                    "the frame replicates to client {client} what it is due"
                );
            }
        }
        elapsed
    }
}

/// What a client holds of the server's entities after the timed frame.
#[derive(Debug, PartialEq, Eq)]
struct Received {
    /// The entities whose component holds the timed frame's value.
    entities: usize,
    /// Those that came as predicted ones.
    predicted: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each case of the rooms replicates to each of its 4 clients its room's 250 of the 1000
    /// entities, as predicted ones, and none of another room's: `Case::time` asserts it.
    #[test]
    fn a_rooms_case_replicates_to_each_client_its_rooms_entities() {
        for (_, case) in Case::ROOMS {
            assert_eq!(
                [0, 3].map(|client| case.due(client)),
                [250, 250].map(|entities| Received {
                    entities,
                    predicted: entities
                })
            );
            case.time(1);
        }
    }
}
