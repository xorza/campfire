use campfire_common::{PlayerSlot, StableNumber, Tick};
use campfire_sim::StableId;

use crate::dropped_orders::{DroppedOrder, DroppedOrders};

#[test]
fn an_order_no_one_took_marks_its_drops_untaken() {
    let player_slot = PlayerSlot::new(0);
    let id = StableId::from(StableNumber::new(3));
    let mut dropped = DroppedOrders::<u8>::default();
    dropped.start(Tick::new(4));
    assert_eq!(dropped.tick(), Tick::new(4));
    // The first order drops for no unit and no one takes it; the second is taken by one unit
    // and dropped by another.
    dropped.open(player_slot, 0);
    dropped.refuse(None, 7);
    dropped.open(player_slot, 1);
    dropped.take();
    dropped.refuse(Some(id), 9);
    dropped.close();
    let drop = |number, unit, cause, untaken| DroppedOrder {
        player_slot,
        number,
        unit,
        cause,
        untaken,
    };
    let entries = [drop(0, None, 7, true), drop(1, Some(id), 9, false)];
    assert_eq!(dropped.iter().copied().collect::<Vec<_>>(), entries);
    assert_eq!((&dropped).into_iter().count(), 2);
    assert_eq!(dropped.untaken().copied().collect::<Vec<_>>(), [entries[0]]);

    // An order two of whose units drop it is untaken once, by its first drop; another player's
    // order of the same number is its own.
    let other = PlayerSlot::new(1);
    dropped.start(Tick::new(5));
    dropped.open(player_slot, 0);
    dropped.refuse(Some(id), 1);
    dropped.refuse(Some(StableId::from(StableNumber::new(4))), 2);
    dropped.open(other, 0);
    dropped.refuse(None, 3);
    dropped.close();
    let firsts: Vec<_> = dropped
        .untaken()
        .map(|drop| (drop.player_slot, drop.cause))
        .collect();
    assert_eq!(firsts, [(player_slot, 1), (other, 3)]);
    assert_eq!(dropped.iter().filter(|drop| drop.untaken).count(), 3);
    // The next tick's record starts empty.
    dropped.start(Tick::new(6));
    assert_eq!((dropped.tick(), dropped.iter().count()), (Tick::new(6), 0));
}
