use std::num::NonZeroU8;

use campfire_math::Num;
use campfire_values::Rank;

use super::*;
use crate::action_slots::slot_times::{SlotCharges, SlotTime};

/// Slots of `actions`, each learned, of one kind.
fn slots_of<const N: usize>(actions: [u32; N], kind: SlotKind) -> ActionSlots {
    ActionSlots::new(actions.map(|action| (ActionId::new(action), kind, Some(Rank::FIRST))))
}

/// The first tick each slot may start again.
fn ready(times: &SlotTimes) -> Vec<u64> {
    times.iter().map(|time| time.ready_at.get()).collect()
}

#[test]
#[should_panic(expected = "a unit's slots each have a time")]
fn times_of_other_slots_than_the_units_fail_where_a_zip_would_drop_some() {
    // Times of one slot, read against two: a zip would stop after the first, as if the second
    // slot held no action, where the pairing panics.
    let kind = SlotKind::new(0);
    let one = slots_of([0], kind);
    let mut times = SlotTimes::ready(&one);
    let two = one.with_empty(kind, 1);
    Cooldowns::of(&mut times, None).cut(
        &two,
        SlotSelect::Kind(kind),
        Cut::Share(Num::QUARTER),
        Tick::ZERO,
    );
}

#[test]
fn a_cut_of_any_cooldown_keeps_its_share_rounded_up_to_a_tick() {
    let kind = SlotKind::new(0);
    let slots = slots_of([0], kind);
    let mut times = SlotTimes::ready(&slots);
    let mut cooldowns = Cooldowns::of(&mut times, None);
    // From tick 0, a cooldown to the tick limit, 2⁶² ticks, past what a number holds whole,
    // and a charge 3 ticks off. A quarter cut keeps 3 · 2⁶⁰ ticks of the first exactly, and
    // 2.25 of the second, which rounds up to 3.
    cooldowns.commit(SlotCommit::cooling(0, Tick::ZERO, Tick::LIMIT));
    let charges = SlotCharges {
        count: 0,
        next: Tick::new(3),
    };
    cooldowns.times.set_charges(0, Some(charges));
    let quarter = Cut::Share(Num::QUARTER);
    cooldowns.cut(&slots, SlotSelect::Kind(kind), quarter, Tick::ZERO);
    let time = cooldowns.times.slot(0).unwrap();
    assert_eq!(time.ready_at, Tick::new(3 << 60));
    assert_eq!(time.charges.map(|charges| charges.next), Some(Tick::new(3)));
    // A whole cut leaves none; a cut of another kind's slots none of these.
    let other = SlotSelect::Kind(SlotKind::new(1));
    cooldowns.cut(&slots, other, Cut::Share(Num::ONE), Tick::ZERO);
    assert_eq!(ready(cooldowns.times), [3 << 60]);
    let all = SlotSelect::Kind(kind);
    cooldowns.cut(&slots, all, Cut::Share(Num::ONE), Tick::ZERO);
    assert_eq!(ready(cooldowns.times), [0]);
    // At tick 10, a cooldown to tick 50 has 40 left: 15 off its action keeps 25, to tick 35,
    // where 15 off another action keeps all, and 100 off keeps none, to tick 10, not before.
    cooldowns.commit(SlotCommit::cooling(0, Tick::ZERO, Tick::new(50)));
    let now = Tick::new(10);
    let of = |action| SlotSelect::Action(ActionId::new(action));
    cooldowns.cut(&slots, of(0), Cut::By(Ticks::new(15)), now);
    assert_eq!(ready(cooldowns.times), [35]);
    cooldowns.cut(&slots, of(1), Cut::By(Ticks::new(15)), now);
    assert_eq!(ready(cooldowns.times), [35]);
    cooldowns.cut(&slots, of(0), Cut::By(Ticks::new(100)), now);
    assert_eq!(ready(cooldowns.times), [10]);
    // A cut of a cooldown that waits takes off what is left with the wait: to tick 30, waiting
    // since tick 10, it is ready by tick 35 at tick 15, 20 left; 10 off keeps 10, to tick 25,
    // waiting from 15 on.
    let waiting = SlotTime {
        ready_at: Tick::new(30),
        waits_from: Some(Tick::new(10)),
        ..SlotTime::READY
    };
    *cooldowns.times.slot_mut(0) = waiting;
    cooldowns.cut(&slots, of(0), Cut::By(Ticks::new(10)), Tick::new(15));
    let cut = SlotTime {
        ready_at: Tick::new(25),
        waits_from: Some(Tick::new(15)),
        ..waiting
    };
    assert_eq!(cooldowns.times.slot(0), Some(cut));
    // A commit at tick 20 to tick 50 starts its wait again from 20.
    cooldowns.commit(SlotCommit::cooling(0, Tick::new(20), Tick::new(50)));
    let committed = SlotTime {
        ready_at: Tick::new(50),
        waits_from: Some(Tick::new(20)),
        ..waiting
    };
    assert_eq!(cooldowns.times.slot(0), Some(committed));
}

#[test]
fn a_set_puts_each_slot_of_the_action_and_its_player_at_the_tick() {
    // Slots K, U, K, all to tick 30; the player keeps K's cooldown alone, to tick 30.
    let slots = slots_of([0, 1, 0], SlotKind::new(0));
    let k = ActionId::new(0);
    let mut times = SlotTimes::ready(&slots);
    let mut player = PlayerCooldowns::default();
    player.cool_down(k, Tick::new(30));
    let mut cooldowns = Cooldowns::of(&mut times, Some(&mut player));
    for slot in 0..3 {
        cooldowns.commit(SlotCommit::cooling(slot, Tick::ZERO, Tick::new(30)));
    }
    let set = |action, player, ready_at| CooldownSet {
        action,
        player,
        now: Tick::new(5),
        ready_at: Tick::new(ready_at),
    };
    cooldowns.set(&slots, set(k, Some(k), 12));
    assert_eq!(ready(cooldowns.times), [12, 30, 12]);
    // U is its unit's own, and a time later than what is left sets it as well.
    cooldowns.set(&slots, set(ActionId::new(1), None, 90));
    assert_eq!(ready(cooldowns.times), [12, 90, 12]);
    let mut kept = PlayerCooldowns::default();
    kept.cool_down(k, Tick::new(12));
    assert_eq!(player, kept);
}

#[test]
fn a_cut_reaches_the_player_that_keeps_the_cooldown_once_an_action() {
    // Slots K, U, K of one kind, each to tick 30. The player keeps K's cooldown, to tick 30, and
    // that of L, which the unit does not hold; U is the unit's own.
    let kind = SlotKind::new(0);
    let [k, u, l] = [0, 1, 2].map(ActionId::new);
    let slots = slots_of([0, 1, 0], kind);
    let cooled = || {
        let mut times = SlotTimes::ready(&slots);
        for slot in 0..3 {
            Cooldowns::of(&mut times, None).commit(SlotCommit::cooling(
                slot,
                Tick::ZERO,
                Tick::new(30),
            ));
        }
        times
    };
    let held = |k_at, l_at| {
        let mut player = PlayerCooldowns::default();
        player.cool_down(k, Tick::new(k_at));
        player.cool_down(l, Tick::new(l_at));
        player
    };
    let (now, ten) = (Tick::new(5), Cut::By(Ticks::new(10)));
    // At tick 5 each has 25 left, and 10 off keeps 15, to tick 20: the player's K once, not once
    // for each of the two slots that hold it, which would leave it at tick 10.
    let (mut times, mut player) = (cooled(), held(30, 30));
    let mut cooldowns = Cooldowns::of(&mut times, Some(&mut player));
    cooldowns.cut(&slots, SlotSelect::Kind(kind), ten, now);
    assert_eq!(ready(&times), [20, 20, 20]);
    assert_eq!(player, held(20, 30));
    // A cut of U alone is the unit's: the player holds no time of U, and gains none.
    let mut cooldowns = Cooldowns::of(&mut times, Some(&mut player));
    cooldowns.cut(&slots, SlotSelect::Action(u), ten, now);
    assert_eq!(ready(&times), [20, 10, 20]);
    assert_eq!(player, held(20, 30));
    assert_eq!(player.ready_at(u), Tick::ZERO);
    // A cut of K's slots cuts the player's K again, and of a kind no slot is of, nothing.
    let mut cooldowns = Cooldowns::of(&mut times, Some(&mut player));
    cooldowns.cut(&slots, SlotSelect::Action(k), ten, now);
    cooldowns.cut(&slots, SlotSelect::Kind(SlotKind::new(1)), ten, now);
    assert_eq!(ready(&times), [10, 10, 10]);
    assert_eq!(player, held(10, 30));
    // A unit of no player: its slots alone.
    let mut alone = cooled();
    Cooldowns::of(&mut alone, None).cut(&slots, SlotSelect::Kind(kind), ten, now);
    assert_eq!(ready(&alone), [20, 20, 20]);
}

#[test]
fn a_cooldown_its_player_keeps_starts_on_the_slot_and_on_the_player() {
    let slots = slots_of([0, 1], SlotKind::new(0));
    let k = ActionId::new(0);
    let (mut times, mut player) = (SlotTimes::ready(&slots), PlayerCooldowns::default());
    let mut cooldowns = Cooldowns::of(&mut times, Some(&mut player));
    let kept = |slot, ready_at| SlotCommit {
        player: Some(k),
        ..SlotCommit::cooling(slot, Tick::ZERO, Tick::new(ready_at))
    };
    cooldowns.commit(kept(0, 40));
    // A slot whose action the unit keeps leaves the player's times.
    cooldowns.commit(SlotCommit::cooling(1, Tick::ZERO, Tick::new(50)));
    assert_eq!(ready(&times), [40, 50]);
    assert_eq!(player.ready_at(k), Tick::new(40));
    assert_eq!(player.ready_at(ActionId::new(1)), Tick::ZERO);
    // A unit of no player keeps the slot's time alone.
    Cooldowns::of(&mut times, None).commit(kept(0, 60));
    assert_eq!(ready(&times), [60, 50]);
    assert_eq!(player.ready_at(k), Tick::new(40));
}

#[test]
fn a_commit_spends_its_cooldown_a_charge_and_turns_its_toggle_on() {
    let slots = slots_of([0], SlotKind::new(0));
    let (mut times, mut player) = (SlotTimes::ready(&slots), PlayerCooldowns::default());
    times.set_charges(
        0,
        Some(SlotCharges {
            count: 3,
            next: Tick::ZERO,
        }),
    );
    let rule = ChargeRule {
        max: NonZeroU8::new(3).unwrap(),
        recharge: Ticks::new(10),
    };
    let commit = |now: u64, toggle: bool, player| SlotCommit {
        slot: 0,
        now: Tick::new(now),
        ready_at: Tick::new(now + 4),
        charges: Some(rule),
        toggle,
        player,
    };
    let kept = ActionId::new(0);
    // At its most, the first charge spent starts the timer: the next comes 10 ticks from 5. Its
    // player keeps the cooldown, to the same tick.
    Cooldowns::of(&mut times, Some(&mut player)).commit(commit(5, true, Some(kept)));
    let time = times.slot(0).unwrap();
    assert_eq!(time.ready_at, Tick::new(9));
    assert_eq!(
        time.charges,
        Some(SlotCharges {
            count: 2,
            next: Tick::new(15),
        })
    );
    assert!(time.toggle);
    assert_eq!(player.ready_at(kept), Tick::new(9));
    // Below its most, a second keeps the timer, and a commit with no toggle leaves it on; one
    // of an action the unit keeps leaves the player's time.
    Cooldowns::of(&mut times, Some(&mut player)).commit(commit(7, false, None));
    let time = times.slot(0).unwrap();
    assert_eq!(time.ready_at, Tick::new(11));
    assert_eq!(
        time.charges,
        Some(SlotCharges {
            count: 1,
            next: Tick::new(15),
        })
    );
    assert!(time.toggle);
    assert_eq!(player.ready_at(kept), Tick::new(9));
}
