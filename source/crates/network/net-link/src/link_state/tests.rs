use campfire_net_payload::OutgoingPayload;
use campfire_net_payload::PacketNumber;
use campfire_net_payload::PayloadKind;
use campfire_net_payload::PayloadToken;

use super::*;

/// A link that unlinks keeps nothing of its packet session: no budget and no queued send or
/// accept. Another entity's link keeps its own.
#[test]
fn an_unlinked_link_holds_nothing_of_its_last_connection() {
    let mut world = World::new();
    let queued = || {
        let mut link = Link::default();
        link.packet_session.set_room(100, 0, usize::MAX);
        link.packet_session.send(
            PayloadToken(1),
            PayloadKind::new(0),
            OutgoingPayload::buffer(&[]),
        );
        link.packet_session.accept(PacketNumber(2));
        link
    };
    let entity = world.spawn((queued(), Linked)).id();
    let other = world.spawn((queued(), Linked)).id();

    world.entity_mut(entity).insert(Unlinked {
        reason: UnlinkReason::TimedOut,
    });
    let mut link = world.get_mut::<Link>(entity).unwrap();
    assert_eq!(link.packet_session.budget(), 0);
    assert_eq!(link.packet_session.take_sends().count(), 0);
    assert_eq!(link.packet_session.take_accepted().count(), 0);
    let mut other = world.get_mut::<Link>(other).unwrap();
    assert_eq!(other.packet_session.budget(), 100);
    assert_eq!(other.packet_session.take_sends().count(), 1);
    assert_eq!(other.packet_session.take_accepted().count(), 1);
}

/// Which of the three states an entity holds.
fn states(world: &World, entity: Entity) -> [bool; 3] {
    let entity = world.entity(entity);
    [
        entity.contains::<Linking>(),
        entity.contains::<Linked>(),
        entity.contains::<Unlinked>(),
    ]
}

/// A link holds the state it was given last, alone, but a `Linking` on a linked link, which
/// is undone.
#[test]
fn a_link_holds_one_state() {
    let mut world = World::new();
    let entity = world.spawn_empty().id();
    let unlinked = || Unlinked {
        reason: UnlinkReason::TimedOut,
    };

    world.entity_mut(entity).insert(Linking);
    assert_eq!(states(&world, entity), [true, false, false]);
    world.entity_mut(entity).insert(Linked);
    assert_eq!(states(&world, entity), [false, true, false]);
    world.entity_mut(entity).insert(Linking);
    assert_eq!(states(&world, entity), [false, true, false]);
    world.entity_mut(entity).insert(unlinked());
    assert_eq!(states(&world, entity), [false, false, true]);
    world.entity_mut(entity).insert(Linking);
    assert_eq!(states(&world, entity), [true, false, false]);
    world.entity_mut(entity).insert(unlinked());
    assert_eq!(states(&world, entity), [false, false, true]);
    world.entity_mut(entity).insert(Linked);
    assert_eq!(states(&world, entity), [false, true, false]);
}
