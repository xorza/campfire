use bevy_replicon::client::server_mutate_ticks::ServerMutateTicks;
use bevy_replicon::shared::backend::channels::ServerChannel;
use campfire_log::{LogLevel, LogLine};
use campfire_net_connection::NetworkTarget;
use campfire_net_core::NetTick;
use campfire_net_link::Unlinked;
use campfire_net_stepper::Stepper;
use campfire_net_stepper::{ProtocolLayer, StepperSetup};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::*;
use crate::app_component_ext::AppComponentExt;
use crate::fixtures::protocol::CompA;
use crate::fixtures::replication_layer::ReplicationStack;
use crate::fixtures::steps::ClientCopies;
use crate::fixtures::steps::PROPAGATION_FRAMES;
use crate::pre_spawned::PreSpawned;
use crate::pre_spawned_receiver::PreSpawnedReceiver;
use crate::replication_target::Replicate;

/// A client that disconnects despawns each entity it received, one it holds disabled among
/// them, and the other client keeps its copy.
#[test]
fn a_disconnect_despawns_the_received_entities_of_its_client_alone() {
    let mut stepper = Stepper::new(
        ReplicationStack::default(),
        StepperSetup::with_plain_clients(2),
    );
    let mut spawn = || {
        let world = stepper.server_world_mut();
        world.spawn(Replicate::to_clients(NetworkTarget::All)).id()
    };
    let [server_entity, rider] = [spawn(), spawn()];
    stepper.frame_step(PROPAGATION_FRAMES);
    let copies = [0, 1].map(|client| stepper.client_copy(client, server_entity).unwrap());
    for (client, copy) in copies.into_iter().enumerate() {
        let copy = stepper.client_world(client).entity(copy);
        assert!(copy.contains::<Remote>());
    }
    let riding = stepper.client_copy(1, rider).unwrap();
    stepper
        .client_world_mut(1)
        .entity_mut(riding)
        .insert(Disabled);

    stepper.disconnect(1);
    stepper.frame_step(PROPAGATION_FRAMES);
    assert!(stepper.client_world(0).get_entity(copies[0]).is_ok());
    assert!(stepper.client_world(1).get_entity(copies[1]).is_err());
    assert!(stepper.client_world(1).get_entity(riding).is_err());
}

/// A client that disconnects despawns the entities it pre-spawned that no entity of its server
/// matched: no later state of that server reaches their tick.
#[test]
fn a_disconnect_despawns_the_unmatched_pre_spawns() {
    let mut stepper = Stepper::new(ReplicationStack::default(), StepperSetup::single());
    let pre_spawned = stepper.client_fixed_update(0, |world| world.spawn(PreSpawned::new(1)).id());
    let tick = stepper.client_tick(0);
    let receiver = stepper.client_world(0).resource::<PreSpawnedReceiver>();
    assert_eq!(receiver.unmatched, [(tick, pre_spawned)]);

    stepper.disconnect(0);
    stepper.frame_step(PROPAGATION_FRAMES);
    assert!(stepper.client_world(0).get_entity(pre_spawned).is_err());
    let receiver = stepper.client_world(0).resource::<PreSpawnedReceiver>();
    assert_eq!(receiver.unmatched, []);
}

/// A `Persistent` marker on a received entity exempts only that entity from disconnect cleanup,
/// which turns it into a local entity: as a child of an entity the cleanup despawns, it outlives
/// its parent and loses its parent.
#[test]
fn a_persistent_entity_survives_a_disconnect() {
    let mut stepper = Stepper::new(
        ReplicationStack::default(),
        StepperSetup::with_plain_clients(2),
    );

    let server_entity = stepper
        .server_world_mut()
        .spawn((Replicate::to_clients(NetworkTarget::All),))
        .id();
    let persistent_server_entity = stepper
        .server_world_mut()
        .spawn((
            Replicate::to_clients(NetworkTarget::All),
            ChildOf(server_entity),
        ))
        .id();
    stepper.frame_step(PROPAGATION_FRAMES);

    let persistent_client_entity = stepper
        .client_copy(1, persistent_server_entity)
        .expect("persistent entity should be replicated to client 1");
    let client_entity = stepper
        .client_copy(1, server_entity)
        .expect("the parent should be replicated to client 1");
    stepper
        .client_world_mut(1)
        .entity_mut(persistent_client_entity)
        .insert(Persistent);

    stepper.disconnect(1);
    stepper.frame_step(3);

    assert!(
        stepper
            .client_world(1)
            .get_entity(persistent_client_entity)
            .is_ok(),
        "Persistent replicated entity should survive disconnect"
    );
    assert!(
        stepper.client_world(1).get_entity(client_entity).is_err(),
        "Non-persistent replicated entity should be despawned on disconnect"
    );
    let kept = stepper.client_world(1).entity(persistent_client_entity);
    assert!(!kept.contains::<Remote>());
    assert!(!kept.contains::<ConfirmHistory>());
    assert!(!kept.contains::<ChildOf>());
    assert!(!kept.contains::<RemoteParent>());

    // A reconnect replicates the server's entity anew, beside the local copy.
    stepper.reconnect(1);
    stepper.frame_step(10);
    let replicated_again = stepper
        .client_copy(1, persistent_server_entity)
        .expect("the server's entity replicates again after the reconnect");
    assert_ne!(replicated_again, persistent_client_entity);
    assert!(
        stepper
            .client_world(1)
            .entity(replicated_again)
            .contains::<Remote>()
    );
    assert!(
        stepper
            .client_world(1)
            .get_entity(persistent_client_entity)
            .is_ok()
    );
}

/// A `Persistent` marker on the receiver exempts all received entities from disconnect cleanup.
#[test]
fn a_persistent_receiver_keeps_its_entities_on_a_disconnect() {
    let mut stepper = Stepper::new(
        ReplicationStack::default(),
        StepperSetup::with_plain_clients(2),
    );

    let server_entity = stepper
        .server_world_mut()
        .spawn((Replicate::to_clients(NetworkTarget::All),))
        .id();
    stepper.frame_step(PROPAGATION_FRAMES);

    let client_entity = stepper
        .client_copy(1, server_entity)
        .expect("entity should be replicated to client 1");
    let receiver = stepper.client_entity(1);
    stepper
        .client_world_mut(1)
        .entity_mut(receiver)
        .insert(Persistent);

    stepper.disconnect(1);
    stepper.frame_step(3);

    assert!(
        stepper.client_world(1).get_entity(client_entity).is_ok(),
        "Persistent receiver should preserve its replicated entities"
    );
}

/// Removing `ReplicationReceiver` performs the same cleanup as disconnecting its link.
#[test]
fn removing_the_receiver_cleans_up_as_a_disconnect_does() {
    let mut stepper = Stepper::new(ReplicationStack::default(), StepperSetup::single());

    let persistent_server_entity = stepper
        .server_world_mut()
        .spawn((Replicate::to_clients(NetworkTarget::All),))
        .id();
    let server_entity = stepper
        .server_world_mut()
        .spawn((Replicate::to_clients(NetworkTarget::All),))
        .id();
    stepper.frame_step(PROPAGATION_FRAMES);

    let persistent_client_entity = stepper
        .client_copy(0, persistent_server_entity)
        .expect("persistent entity should be replicated to the client");
    let client_entity = stepper
        .client_copy(0, server_entity)
        .expect("the entity should be replicated to the client");
    let confirmed_tick = RepliconTick::new(123);
    let receiver = stepper.client_entity(0);
    {
        let world = stepper.client_world_mut(0);
        world
            .entity_mut(persistent_client_entity)
            .insert(Persistent);
        world
            .resource_mut::<ConfirmedTickMap>()
            .record(confirmed_tick, NetTick::new(456));
        world.entity_mut(receiver).remove::<ReplicationReceiver>();
        world.flush();
    }

    assert!(
        stepper
            .client_world(0)
            .get_entity(persistent_client_entity)
            .is_ok(),
        "Persistent replicated entity should survive receiver removal"
    );
    assert!(
        stepper.client_world(0).get_entity(client_entity).is_err(),
        "Non-persistent replicated entity should be despawned on receiver removal"
    );
    // The confirmed ticks clear with replicon's reset, in the next frame's state transition.
    stepper.frame_step(1);
    assert_eq!(
        stepper
            .client_world(0)
            .resource::<ConfirmedTickMap>()
            .get(confirmed_tick),
        None,
        "Receiver removal should clear the confirmed tick map"
    );

    stepper.frame_step(PROPAGATION_FRAMES);
    assert_eq!(
        stepper
            .client_world(0)
            .resource::<State<ClientState>>()
            .get(),
        &ClientState::Disconnected,
        "Removing ReplicationReceiver should reset Replicon's client state"
    );
}

/// Receiver persistence remains observable while the receiver entity itself is being despawned.
#[test]
fn despawning_a_persistent_receiver_keeps_its_entities() {
    let mut stepper = Stepper::new(ReplicationStack::default(), StepperSetup::single());

    let server_entity = stepper
        .server_world_mut()
        .spawn((Replicate::to_clients(NetworkTarget::All),))
        .id();
    stepper.frame_step(PROPAGATION_FRAMES);

    let client_entity = stepper
        .client_copy(0, server_entity)
        .expect("entity should be replicated to the client");
    let confirmed_tick = RepliconTick::new(123);
    let receiver = stepper.client_entity(0);
    {
        let world = stepper.client_world_mut(0);
        world
            .resource_mut::<ConfirmedTickMap>()
            .record(confirmed_tick, NetTick::new(456));
        world.entity_mut(receiver).insert(Persistent);
        DespawnReplicated.apply(world.entity_mut(receiver));
        world.flush();
    }

    assert!(
        stepper.client_world(0).get_entity(client_entity).is_ok(),
        "Persistent receiver should preserve entities while it is despawned"
    );
    // The confirmed ticks clear with replicon's reset, in the next frame's state transition.
    stepper.frame_step(1);
    assert_eq!(
        stepper
            .client_world(0)
            .resource::<ConfirmedTickMap>()
            .get(confirmed_tick),
        None,
        "Receiver despawn should clear the confirmed tick map"
    );
}

/// `Persistent` only controls disconnect cleanup; sender-replicated despawns still apply.
#[test]
fn a_persistent_entity_honors_a_remote_despawn() {
    let mut stepper = Stepper::new(ReplicationStack::default(), StepperSetup::single());

    let server_entity = stepper
        .server_world_mut()
        .spawn((Replicate::to_clients(NetworkTarget::All),))
        .id();
    stepper.frame_step(PROPAGATION_FRAMES);
    let client_entity = stepper
        .client_copy(0, server_entity)
        .expect("entity should be replicated to the client");
    stepper
        .client_world_mut(0)
        .entity_mut(client_entity)
        .insert(Persistent);

    DespawnReplicated.apply(stepper.server_world_mut().entity_mut(server_entity));
    stepper.frame_step(PROPAGATION_FRAMES);

    assert!(
        stepper.client_world(0).get_entity(client_entity).is_err(),
        "An explicitly replicated despawn should still despawn a persistent entity"
    );
}

/// The stack's receive set holds each system of replicon's, which applies the received
/// replication.
#[test]
fn the_receive_set_holds_replicons_receive() {
    let stepper = Stepper::new(ReplicationStack::default(), StepperSetup::single());
    let graph = stepper
        .client_app(0)
        .get_schedule(PreUpdate)
        .unwrap()
        .graph();
    let replicon = graph
        .systems_in_set(ClientSystems::Receive.intern())
        .unwrap();
    let stack = graph
        .systems_in_set(ReplicationSystems::Receive.intern())
        .unwrap();
    assert!(!replicon.is_empty());
    assert!(replicon.iter().all(|system| stack.contains(system)));
}

/// A link that fails and comes back at once starts its replication afresh: replicon's reset and
/// the confirmed ticks' clear run in one transition, so the client never holds a confirmed tick of
/// the old link that the new one did not map, and the server's mutations reach it again.
#[test]
fn a_link_that_comes_back_at_once_starts_its_replication_afresh() {
    let mut stepper = Stepper::new(ReplicationStack::default(), StepperSetup::single());
    let server_entity = stepper
        .server_world_mut()
        .spawn((Replicate::to_clients(NetworkTarget::All), CompA(0.0)))
        .id();
    let mutate = |stepper: &mut Stepper<ReplicationStack>, value: f32| {
        stepper
            .server_world_mut()
            .entity_mut(server_entity)
            .insert(CompA(value));
        stepper.frame_step(PROPAGATION_FRAMES);
    };
    let held = |stepper: &Stepper<ReplicationStack>| {
        let copy = stepper.client_copy(0, server_entity)?;
        stepper.client_world(0).get::<CompA>(copy).cloned()
    };
    stepper.frame_step(PROPAGATION_FRAMES);
    for value in [1.0, 2.0] {
        mutate(&mut stepper, value);
    }
    assert_eq!(held(&stepper), Some(CompA(2.0)));
    assert!(
        stepper
            .client_world(0)
            .resource::<ConfirmedTickMap>()
            .last_confirmed_tick()
            .is_some()
    );

    stepper.disconnect(0);
    stepper.reconnect(0);
    stepper.frame_step(10);
    for value in [3.0, 4.0] {
        mutate(&mut stepper, value);
    }
    assert_eq!(held(&stepper), Some(CompA(4.0)));
    let world = stepper.client_world(0);
    let replicon = world.resource::<ServerMutateTicks>().last_confirmed_tick();
    let mapped = world.resource::<ConfirmedTickMap>().last_confirmed();
    assert_eq!(mapped.map(|confirmed| confirmed.replicon_tick), replicon);
}

/// A confirmed tick's userdata that is no tick, which no honest server sends, unlinks the server
/// as the frame ends its receive; a connected client before it stays linked.
#[test]
fn a_server_whose_userdata_breaks_the_protocol_is_unlinked() {
    let mut stepper = Stepper::new(
        ReplicationStack::default(),
        StepperSetup::with_plain_clients(1),
    );
    stepper.frame_step(PROPAGATION_FRAMES);
    let client = stepper.client_entity(0);
    let linked = |stepper: &Stepper<ReplicationStack>| {
        !stepper
            .client_world(0)
            .entity(client)
            .contains::<Unlinked>()
    };
    assert!(linked(&stepper));
    stepper
        .client_world_mut(0)
        .resource_mut::<ConfirmedTickMap>()
        .count_invalid_userdata();
    stepper.frame_step(1);
    assert!(!linked(&stepper));
}

/// A component that encodes as one byte, the first of a varint of two, and decodes as the whole
/// varint: its value arrives cut short, as no component of an honest server does.
#[derive(Component, Debug)]
struct CutShort;

impl Serialize for CutShort {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(0x80)
    }
}

impl<'de> Deserialize<'de> for CutShort {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        u16::deserialize(deserializer).map(|_| Self)
    }
}

/// The replication stack with `CutShort` in its protocol.
type CutShortStack = (ReplicationStack, ProtocolLayer);

/// A message Replicon cannot read or apply, which it drops with one error and tells, unlinks
/// the server as the frame ends its receive: the client's world would differ from the server's
/// for good, as the updates are reliable and never sent again. A component that does not
/// decode fails its message in the engine's write function; an update cut short in its header
/// fails in Replicon's own decode, which runs no function of the engine's.
#[test]
fn a_server_whose_message_replicon_refuses_is_unlinked() {
    let stack = || {
        (
            ReplicationStack::default(),
            ProtocolLayer(|app| {
                app.register_component::<CutShort>().replicate();
            }),
        )
    };
    let unlinked = |stepper: &Stepper<CutShortStack>| {
        let link = stepper.client_world(0).entity(stepper.client_entity(0));
        link.get::<Unlinked>().map(|unlinked| unlinked.reason)
    };
    let cases: [fn(&mut Stepper<CutShortStack>); 2] = [
        |stepper| {
            stepper
                .server_world_mut()
                .spawn((CutShort, Replicate::to_clients(NetworkTarget::All)));
        },
        |stepper| {
            let mut messages = stepper.client_world_mut(0).resource_mut::<ClientMessages>();
            messages.insert_received(ServerChannel::Updates, Vec::new());
        },
    ];
    for (case, refuse) in cases.into_iter().enumerate() {
        let mut stepper = Stepper::new(stack(), StepperSetup::with_plain_clients(1));
        stepper.frame_step(PROPAGATION_FRAMES);
        assert_eq!(unlinked(&stepper), None, "{case}");

        refuse(&mut stepper);
        stepper.frame_step(PROPAGATION_FRAMES);
        assert_eq!(
            unlinked(&stepper),
            Some(UnlinkReason::ProtocolViolation),
            "{case}"
        );
        // Replicon's own line of the message it dropped, an error of its crate, which the log's
        // counts count as every error (02-engine-core.md, The log counts its events by level).
        let logged = stepper.log_check().untaken();
        assert_eq!(logged.len(), 1, "{case}: {logged:?}");
        let line = LogLine::parse(&logged[0]).unwrap();
        assert_eq!(line.level, LogLevel::Error, "{case}");
        assert!(
            line.target.starts_with("bevy_replicon"),
            "{case}: {}",
            line.target
        );
    }
}
