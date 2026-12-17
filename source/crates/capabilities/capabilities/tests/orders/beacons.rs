//! A player's beacons in `orders` (04-capabilities/control.md, Beacons): placed by a player's
//! order, at most the mode's count each, and removed by their own player's.

use std::num::NonZeroU8;

use campfire_units::StatusTags;
use campfire_values::TypeScope;

use super::*;

/// An orders match of players 0 and 1, both of team 0, whose mode's beacons are of a type of no
/// parts, 2 a player at once, that type and a hero's.
fn beacon_match() -> (Match, UnitType, UnitType) {
    let mut game = orders_match();
    let core = UnitTypeCore::default();
    let beacon = Units::load_type(&mut game, TypeScope::Mode, "beacon", &core);
    Orders::load_beacons(&mut game, beacon, NonZeroU8::new(2).unwrap());
    let hero = armed(&mut game, fighter_stats(), None);
    Players::spawn(&mut game, 2, 0);
    (game, beacon, hero)
}

/// The order of player's beacon at (`x`, `z`), to none of its units.
fn place(x: Num, z: Num) -> Order {
    Order {
        units: OrderUnits::NONE,
        directive: OrdersDirective::PlaceBeacon {
            at: GroundPoint { x, z },
        }
        .into(),
    }
}

/// Each unit of `unit_type` in `game`, by id: its owner, its team, its place, and whether it holds
/// the beacon's tag.
fn beacons(game: &mut Match, unit_type: UnitType) -> Vec<(StableId, PlayerSlot, Team, Vec3, bool)> {
    let mut query = game.query::<(&StableId, &UnitType, &Owner, &Team, &Position, &StatusTags)>();
    let mut found: Vec<_> = query
        .iter(game)
        .filter(|&(_, &of, ..)| of == unit_type)
        .map(|(&id, _, owner, &team, at, tags)| {
            let tagged = tags.get().contains(Beacons::TAG.tag());
            (id, owner.player_slot(), team, at.get(), tagged)
        })
        .collect();
    found.sort_unstable_by_key(|&(id, ..)| id);
    found
}

#[test]
fn a_player_places_beacons_up_to_the_modes_most_and_removes_its_own() {
    let (mut game, beacon, hero) = beacon_match();
    let zero = Team::new(0);
    // Three in one tick: the first two stand, the second moved within the world's bound, as Zero
    // Hour moves one past the map to its nearest edge; the third passes the most of 2.
    let orders = [
        place(Num::int(3), Num::int(-4)),
        place(Vec3::BOUND + Num::EPSILON, Num::int(5)),
        place(Num::int(1), Num::int(1)),
    ];
    game.step_orders(PlayerSlot::new(0), &orders);
    assert_eq!(dropped(&game), [(None, OrderDropCause::TooManyBeacons)]);
    let placed = beacons(&mut game, beacon);
    let at = |x, z| Vec3::new(x, Num::ZERO, z);
    let [(first, ..), (second, ..)] = placed[..] else {
        panic!("two beacons: {placed:?}");
    };
    assert_eq!(
        placed,
        [
            (
                first,
                PlayerSlot::new(0),
                zero,
                at(Num::int(3), Num::int(-4)),
                true
            ),
            (
                second,
                PlayerSlot::new(0),
                zero,
                at(Vec3::BOUND, Num::int(5)),
                true
            ),
        ]
    );
    // The most counts those that stand: a fourth in a later tick drops too, and player 1, of its
    // own most, places one.
    game.step_orders(PlayerSlot::new(0), &[place(Num::ZERO, Num::ZERO)]);
    assert_eq!(dropped(&game), [(None, OrderDropCause::TooManyBeacons)]);
    game.step_orders(PlayerSlot::new(1), &[place(Num::ZERO, Num::ZERO)]);
    assert_eq!(dropped(&game), []);
    let theirs = beacons(&mut game, beacon)[2];
    assert_eq!((theirs.1, theirs.2), (PlayerSlot::new(1), zero));

    // A removal of the first beacon and of a hero of player 0 removes the beacon alone; the hero
    // is no beacon. Player 1's beacon is not player 0's to remove.
    let hero = Spawn::of(hero, (0, 0, 0))
        .team(zero)
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    let removal = order_to(&[first, hero], OrdersDirective::RemoveBeacon);
    game.step_with(&[(PlayerSlot::new(0), &removal)]);
    let drops = game.resource::<DroppedOrders<OrderDropCause>>();
    let drops: Vec<_> = (drops.iter())
        .map(|drop| (drop.unit, drop.cause, drop.untaken))
        .collect();
    assert_eq!(drops, [(Some(hero), OrderDropCause::NoBeacon, false)]);
    let removal = order_to(&[theirs.0], OrdersDirective::RemoveBeacon);
    game.step_with(&[(PlayerSlot::new(0), &removal)]);
    assert_eq!(dropped(&game), [(None, OrderDropCause::NoUnit)]);
    let standing: Vec<StableId> = (beacons(&mut game, beacon).iter())
        .map(|&(id, ..)| id)
        .collect();
    assert_eq!(standing, [second, theirs.0]);
    // With one removed, player 0 places one again.
    game.step_orders(PlayerSlot::new(0), &[place(Num::ZERO, Num::ZERO)]);
    assert_eq!(dropped(&game), []);
    assert_eq!(beacons(&mut game, beacon).len(), 3);
}

#[test]
fn a_mode_of_no_beacons_drops_both_orders() {
    let mut game = orders_match();
    let hero = armed(&mut game, fighter_stats(), None);
    let hero = Spawn::of(hero, (0, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    game.step_orders(PlayerSlot::new(0), &[place(Num::ZERO, Num::ZERO)]);
    assert_eq!(dropped(&game), [(None, OrderDropCause::NoRule)]);
    let removal = order_to(&[hero], OrdersDirective::RemoveBeacon);
    game.step_with(&[(PlayerSlot::new(0), &removal)]);
    assert_eq!(dropped(&game), [(None, OrderDropCause::NoRule)]);
}
