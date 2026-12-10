use bevy::prelude::{App, EntityRef, Query, ResMut, Resource, Update};
use campfire_net_channels::Channel;
use campfire_net_core::{Instant, LinkDirection};
use campfire_net_emulator::Probability;
use campfire_net_emulator::{DuplexModel, LinkModel, Phase};
use campfire_net_messages::MessageReceiver;
use campfire_net_messages::MessageSender;
use campfire_net_messages::internals::StringMessage;
use campfire_net_stack::internals::FullStack;
use campfire_net_stepper::ClientKind;
use campfire_net_stepper::Stepper;
use campfire_net_stepper::StepperSetup;
use campfire_net_transport::Transport;
use campfire_net_transport::internals::{Channel1, ChannelOrderedReliable};

use campfire_measure::{Allowed, CallSite};

use crate::fixtures::AUDIT;
use crate::fixtures::LINK;

#[derive(Debug, Default, Resource)]
struct Received(usize);

fn count(
    mut receivers: Query<'_, '_, &mut MessageReceiver<StringMessage>>,
    mut received: ResMut<'_, Received>,
) {
    for mut receiver in &mut receivers {
        received.0 += receiver.receive().count();
    }
}

fn received(app: &App) -> usize {
    app.world().resource::<Received>().0
}

fn send_both_ways<C: Channel>(stepper: &mut Stepper<FullStack>) {
    let (client, link) = (stepper.client_entity(0), stepper.client_of_entity(0));
    let empty = StringMessage(String::new());
    MessageSender::send_in::<_, C>(stepper.server_world_mut(), link, empty.clone());
    MessageSender::send_in::<_, C>(stepper.client_world_mut(0), client, empty);
    stepper.frame_step(1);
}

#[track_caller]
fn audit_both_ways<C: Channel>(kind: ClientKind) {
    let mut stepper = Stepper::new(FullStack, StepperSetup::with_clients(kind, 1));
    for app in stepper.apps_mut() {
        app.init_resource::<Received>().add_systems(Update, count);
    }
    send_both_ways::<C>(&mut stepper);
    AUDIT.budget(&LINK).run(|| {
        let server = received(stepper.server_app_mut());
        let client = received(stepper.client_app_mut(0));
        send_both_ways::<C>(&mut stepper);
        assert_eq!(received(stepper.server_app_mut()), server + 1);
        assert_eq!(received(stepper.client_app_mut(0)), client + 1);
    });
}

/// Each frame sends one empty message each way on an unreliable channel, and each side receives
/// one: the server the client's of this frame, as the client runs first, and the client the
/// server's of the frame before, so the first frame runs before the audit. The messages allocate
/// nothing over the idle link.
#[test]
fn messages_both_ways() {
    audit_both_ways::<Channel1>(ClientKind::Plain);
}

/// The same in a sealed packet session of the UDP protocol.
#[test]
fn sealed_messages_both_ways() {
    audit_both_ways::<Channel1>(ClientKind::Udp);
}

/// The same on an ordered reliable channel, which keeps each message until its packet is
/// delivered.
#[test]
fn reliable_messages_both_ways() {
    audit_both_ways::<ChannelOrderedReliable>(ClientKind::Plain);
}

/// The same in a sealed packet session of the UDP protocol.
#[test]
fn sealed_reliable_messages_both_ways() {
    audit_both_ways::<ChannelOrderedReliable>(ClientKind::Udp);
}

/// What an ordered channel allocates for a message that arrives past a gap: its copy out of its
/// packet, so that the packet's buffer goes back to its pool, and the growth of the list of the
/// messages ready to be read as the gap's fill frees more of them at once than any before.
const PAST_GAP: Allowed = Allowed {
    site: CallSite::Function("push_completed"),
    why: "an ordered channel's copy of a message it holds past a gap, or its ready list's growth",
};

/// The growth of a reliable channel's window or of its list of the messages due to be sent,
/// which the outage before the audit does not bring to its largest.
const SENDING: Allowed = Allowed {
    site: CallSite::File("net-channels/src/reliable_send_state.rs"),
    why: "a reliable channel's window or its list of due messages, at a new most",
};

/// The growth of bevy_replicon's list of the packets a frame received, in a frame that takes
/// more of them than any before it.
const RECEIVED: Allowed = Allowed {
    site: CallSite::File("net-replication/src/server_bridge_plugin/mod.rs"),
    why: "bevy_replicon's list of the packets a frame received, at a new most",
};

/// The growth of bevy_replicon's map of the mutation messages a client has not acknowledged yet,
/// which a lossy link's lost acknowledgements fill and empty. hashbrown grows a table whose
/// removals left it too many tombstones to rehash in place, and a removal leaves a tombstone only
/// inside a run of full slots as wide as its probe group: 16 slots with SSE2, which a table of
/// this size never holds, and 8 without, as with NEON, which it does. So only a target of the
/// narrow group makes it, and a budget names no allocation its target never makes.
#[cfg(not(target_feature = "sse2"))]
const UNACKNOWLEDGED: Allowed = Allowed {
    site: CallSite::CrateFile {
        name: "bevy_replicon",
        path: "src/shared/replication/client_ticks.rs",
    },
    why: "bevy_replicon's map of the mutation messages not yet acknowledged, as it grows",
};

/// What a frame of the lossy link allocates at most: the link's own, what its ends allocate for
/// the messages that arrive past a gap, and the growth of a list that takes a burst.
#[cfg(target_feature = "sse2")]
const LOSSY: &[Allowed] = &[
    LINK[0], LINK[1], LINK[2], PAST_GAP, PAST_GAP, SENDING, RECEIVED,
];

/// The same, and the growth of the map only a target of hashbrown's narrow group makes.
#[cfg(not(target_feature = "sse2"))]
const LOSSY: &[Allowed] = &[
    LINK[0],
    LINK[1],
    LINK[2],
    PAST_GAP,
    PAST_GAP,
    SENDING,
    RECEIVED,
    UNACKNOWLEDGED,
];

/// The frames of the outage that fills each end's buffers before the lossy audit, far past the
/// few frames a lost packet takes to be sent again.
const OUTAGE: usize = 20;

/// Each frame sends one message each way on an ordered reliable channel over a link that loses
/// one packet in twenty, by its seed: a lost message is sent again from the buffer that keeps it,
/// and each message that arrives before it is held as a copy; a burst that follows a gap grows
/// the lists it passes through. An outage before the audit brings each buffer that follows the
/// packets in flight past its size under the loss, as a warmup does, and every message sent has
/// arrived once the link is given the time to send the lost again.
#[test]
fn reliable_messages_over_a_lossy_link_stay_in_their_budget() {
    let loss = LinkModel::perfect().with_fixed_loss(Probability::per_mille(50));
    let setup = StepperSetup {
        link: DuplexModel::symmetric(loss),
        ..StepperSetup::single()
    };
    let mut stepper = Stepper::new(FullStack, setup);
    for app in stepper.apps_mut() {
        app.init_resource::<Received>().add_systems(Update, count);
    }
    let before = [
        received(stepper.server_app()),
        received(stepper.client_app(0)),
    ];
    let arrived = |stepper: &Stepper<FullStack>, sent: usize| {
        let arrived = [
            received(stepper.server_app()),
            received(stepper.client_app(0)),
        ];
        arrived == [before[0] + sent, before[1] + sent]
    };
    let phase = |stepper: &Stepper<FullStack>, phase: fn(Instant) -> Phase| {
        let now = Instant::from_elapsed(stepper.now());
        for direction in [LinkDirection::ClientToServer, LinkDirection::ServerToClient] {
            let wire = stepper.client_link(0);
            stepper.network().add_phase(wire, direction, phase(now));
        }
    };
    let mut sent = 0;
    phase(&stepper, Phase::outage);
    for _ in 0..OUTAGE {
        send_both_ways::<ChannelOrderedReliable>(&mut stepper);
        sent += 1;
    }
    phase(&stepper, |now| {
        Phase::recovery(
            now,
            LinkModel::perfect().with_fixed_loss(Probability::per_mille(50)),
        )
    });
    stepper.step_until(100, "the outage's messages arrived", |stepper| {
        arrived(stepper, sent)
    });
    AUDIT.budget(LOSSY).run(|| {
        send_both_ways::<ChannelOrderedReliable>(&mut stepper);
        sent += 1;
    });
    stepper.step_until(100, "every message sent arrived", |stepper| {
        arrived(stepper, sent)
    });
    let resent = |end: EntityRef<'_>| {
        let counts = end.get::<Transport>().unwrap().channels().counts();
        counts.resent_messages
    };
    assert!(
        resent(stepper.client(0)) > 0,
        "the client sent a lost message again"
    );
    assert!(
        resent(stepper.client_of(0)) > 0,
        "the server sent a lost message again"
    );
}
