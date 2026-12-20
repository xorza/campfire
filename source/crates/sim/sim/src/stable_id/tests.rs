use bevy_ecs::world::World;
use campfire_codec::Binary;

use super::*;
use crate::id_allocator::IdAllocator;
use crate::sim_world::SimWorld;

#[test]
fn index_follows_spawn_despawn_and_replace() {
    let mut world = World::new();
    world.init_resource::<EntityIndex>();
    world.init_resource::<IdAllocator>();
    let first = world.resource_mut::<IdAllocator>().allocate();
    let second = world.resource_mut::<IdAllocator>().allocate();
    let entity = world.spawn(first).id();
    assert_eq!(world.entity_of(first), Some(entity));

    world.entity_mut(entity).insert(second);
    assert_eq!(world.entity_of(first), None);
    assert_eq!(world.entity_of(second), Some(entity));

    world.despawn(entity);
    assert_eq!(world.resource::<EntityIndex>().iter().count(), 0);
    // Ids are never reused: the next one follows the last allocated.
    let third = world.resource_mut::<IdAllocator>().allocate();
    assert_eq!(third.get(), 2);
    // The named ids: the match's at 2⁶³, then each player's by player slot, none of them
    // allocated; they sort after every allocated id.
    let player = StableId::of_player(PlayerSlot::new(5));
    assert_eq!(
        [StableId::MATCH.get(), player.get()],
        [1 << 63, (1 << 63) + 6]
    );
    assert!(third.is_allocated() && !StableId::MATCH.is_allocated() && !player.is_allocated());
    let named = world.spawn(player).id();
    world.spawn(third);
    assert_eq!(world.entity_of(player), Some(named));
    assert_eq!(
        world.resource::<EntityIndex>().last_allocated(),
        Some(third)
    );
    // An id's number, as a plain value holds it, is the same number on the wire, and gives
    // the id back.
    let number = StableNumber::from(player);
    assert_eq!(number.get(), player.get());
    assert_eq!(StableId::from(number), player);
    assert_eq!(Binary::encode(&number), Binary::encode(&player));
    // A script's whole number is the id of that number; a negative one, whose bits are a
    // named id's, is none.
    assert_eq!(StableId::from_int(2), Some(third));
    assert_eq!(StableId::from_int(i64::MIN), None);
    assert_eq!(StableId::from_int(-1), None);
}

#[test]
#[should_panic(expected = "StableId(1) is already in use")]
fn two_entities_of_one_id_are_refused_in_every_build() {
    let mut world = World::new();
    world.init_resource::<EntityIndex>();
    world.spawn(StableId::new(1));
    world.spawn(StableId::new(1));
}
