use std::num::NonZeroU32;

use bevy_ecs::system::SystemState;
use campfire_declarations::{ById, ByIdBuilder};

use super::*;
use crate::build_book::BuildBook;
use crate::mode_limits_data::LimitData;
use crate::mode_supply_data::ModeSupplyData;
use crate::supply_data::SupplyData;

/// The holdings of `world` as they follow its units.
fn follow(world: &mut World, state: &mut SystemState<(ResMut<'_, Holdings>, OwnedUnits<'_, '_>)>) {
    let (mut holdings, owned) = state.get_mut(world).unwrap();
    holdings.follow(&owned);
    state.apply(world);
}

#[test]
fn a_unit_that_takes_a_freed_index_before_the_follow_replaces_the_share_the_index_held() {
    // Depots give 4, are held and count for the limit 0; a mode of a most of 10.
    let depot = UnitType::new(1);
    let mut types = ByIdBuilder::default();
    types.set(
        depot,
        SupplyData {
            cost: 0,
            provides: 4,
        },
    );
    let mut world = World::new();
    world.insert_resource(SupplyBook(Some(ModeSupplyData { max: 10 })));
    world.insert_resource(SupplyCostBook::new(types.build(), &ById::default()));
    world.insert_resource(PowerBook(None));
    let most = LimitData::Count(NonZeroU32::MIN);
    let book = LimitBook::of(
        vec![most],
        &[(depot, 0)],
        &ById::default(),
        &BuildBook::default(),
    );
    world.insert_resource(book);
    world.init_resource::<Holdings>();
    world.add_observer(Holdings::inserted);
    world.add_observer(Holdings::removed);
    let mut state = SystemState::new(&mut world);
    let player = PlayerSlot::new(0);
    let owned = (Owner::new(player), depot);
    let first = world.spawn(owned).id();
    let second = world.spawn(owned).id();
    follow(&mut world, &mut state);
    let holdings = world.resource::<Holdings>();
    assert_eq!(holdings.cap(player, 10), 8);
    assert!(holdings.held_at(player, depot).is_ok());
    assert_eq!(holdings.limit_count(player, LimitKey(0)), 2);
    // The first despawns and a new depot takes its index, of the next generation, before the
    // next follow: the follow takes out the first's share as it counts the new one,
    // 8 - 4 + 4 = 8, not 12.
    let reused = world.despawn_no_free(first).unwrap();
    let third = world.spawn_at(reused, owned).unwrap().id();
    assert_eq!((third.index(), third == first), (first.index(), false));
    follow(&mut world, &mut state);
    let holdings = world.resource::<Holdings>();
    assert_eq!(holdings.cap(player, 10), 8);
    assert_eq!(holdings.held[0].count, 2);
    assert_eq!(holdings.limit_count(player, LimitKey(0)), 2);
    // The marks go in entity order, the older generation first; counted the other way, the
    // new depot's count still takes out the share of the one gone whose index it took, and
    // the count of the one gone leaves the new one's.
    let reused = world.despawn_no_free(third).unwrap();
    let fourth = world.spawn_at(reused, owned).unwrap().id();
    let (mut holdings, owned) = state.get_mut(&mut world).unwrap();
    holdings.marked.clear();
    holdings.recount(fourth, &owned);
    holdings.recount(third, &owned);
    assert_eq!(holdings.cap(player, 10), 8);
    assert_eq!(holdings.held[0].count, 2);
    assert_eq!(holdings.limit_count(player, LimitKey(0)), 2);
    state.apply(&mut world);
    let third = fourth;
    // Both go: nothing is given, and no depot is held.
    world.despawn(second);
    world.despawn(third);
    follow(&mut world, &mut state);
    let holdings = world.resource::<Holdings>();
    assert_eq!(holdings.cap(player, 10), 0);
    assert!(holdings.held.is_empty());
    assert!(holdings.limited.is_empty());
    assert!(holdings.counted.is_empty());
}

#[test]
fn a_cap_is_what_the_units_give_at_most_the_max_and_a_reserve_adds_to_what_is_used_and_limited() {
    let [first, second, absent] = [0, 1, 5].map(PlayerSlot::new);
    let producer = Entity::from_raw_u32(3).unwrap();
    let mut holdings = Holdings {
        players: vec![
            SupplySums { used: 7, given: 30 },
            SupplySums { used: 2, given: 8 },
        ],
        units: vec![
            None,
            None,
            None,
            Some(Share {
                entity: producer,
                owner: first,
                supply: UnitSupply { used: 7, given: 30 },
                held: None,
                power: Num::ZERO,
            }),
        ],
        ..Holdings::default()
    };
    assert_eq!(
        [
            holdings.cap(first, 20),
            holdings.cap(second, 20),
            holdings.cap(absent, 20)
        ],
        [20, 8, 0]
    );
    // 7 + 13 = 20 fits a cap of 20; 7 + 14 does not.
    assert!(holdings.has_room(first, 13, 20) && !holdings.has_room(first, 14, 20));
    // Two trains of the key 1 join the queue, the first of 13 supply, the second of none: the
    // key counts 2 of the first player's, and none of the other key's or player's.
    let [other, key] = [LimitKey(0), LimitKey(1)];
    let reserved = Reserved {
        owner: first,
        supply: 13,
        limit: Some(key),
    };
    holdings.reserve(producer, reserved);
    let reserved = Reserved {
        owner: first,
        supply: 0,
        limit: Some(key),
    };
    holdings.reserve(producer, reserved);
    assert_eq!(holdings.used(first), 20);
    assert!(holdings.has_room(first, 0, 20) && !holdings.has_room(first, 1, 20));
    let counts = [(first, key), (first, other), (second, key)];
    let counts = counts.map(|(owner, key)| holdings.limit_count(owner, key));
    assert_eq!(counts, [2, 0, 0]);
    // The producer's share holds the reserve, so a count of its queue takes out all 20, and
    // both of the key.
    let share = holdings.units[3].unwrap();
    assert_eq!(share.supply.used, 20);
    holdings.take(share);
    assert_eq!((holdings.used(first), holdings.cap(first, 20)), (0, 0));
    assert_eq!(holdings.limit_count(first, key), 0);
    assert!(holdings.limited.is_empty());
    assert!(holdings.counted.is_empty());
}
