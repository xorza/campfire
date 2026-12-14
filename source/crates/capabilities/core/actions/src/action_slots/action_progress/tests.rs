use campfire_script::HookSet;
use campfire_sim::IdAllocator;
use campfire_units::PoolCost;
use campfire_values::{ActionId, PackageIndex, Rank};

use super::*;
use crate::action::{Action, Aim};
use crate::action_call::{ActionCall, DueCast};
use crate::action_cooldown::{ActionCooldown, SlotCooling};
use crate::action_range::ActionRange;
use crate::channel_call::ChannelCall;
use crate::internals::LooseDues;
use crate::rank_values::{ChannelRule, CostRun};
use crate::slot_kind::SlotKind;

/// A start from the origin, of no charge.
const START: ActionStart = ActionStart {
    origin: Vec3::ZERO,
    charge: None,
};

/// An aim at `unit`, as an order names it, with the weapon of slot 0 chosen and a pre-attack of
/// slot 1 done at tick 5.
fn armed(at: AimedAt) -> HeldAim {
    HeldAim {
        at,
        weapon: Some(0),
        pre_attack: Some(PreAttack {
            slot: 1,
            done_at: Tick::new(5),
            spent: false,
        }),
    }
}

/// A progress of `aim`, with an attack of slot 0 in its windup at the unit it aims at, if one.
fn attacking(aim: Option<HeldAim>) -> ActionProgress {
    let underway = aim.map(|aim| InProgress::Attack {
        slot: 0,
        target: aim.aim(),
        started: Tick::new(7),
        resolves_at: Tick::new(9),
    });
    ActionProgress {
        underway,
        aim,
        interrupted: [None; 2],
    }
}

#[test]
fn an_aim_at_another_unit_starts_afresh_and_one_at_the_same_keeps_what_it_chose() {
    let mut ids = IdAllocator::default();
    let [a, b] = [ids.allocate(), ids.allocate()];
    let mut loose = LooseDues::default();
    let attack = |unit| AimedAt::Attack(AttackTarget::ordered(AttackAim::Enemy(unit)));
    let scanned = |unit| AimedAt::Attack(AttackTarget::scanned(unit));
    let fresh = |at| attacking(Some(HeldAim::at(at)));

    // An attack target of another unit, from no aim, an attack target and a turret's: the
    // weapon chosen and the pre-attack go, and an attack in its windup is cancelled.
    for from in [
        None,
        Some(armed(attack(a))),
        Some(armed(AimedAt::Turret(a))),
    ] {
        let mut progress = attacking(from);
        progress.set_attack_target(
            Some(AttackTarget::ordered(AttackAim::Enemy(b))),
            &mut loose.dues(),
        );
        let after = ActionProgress {
            underway: None,
            ..fresh(attack(b))
        };
        assert_eq!(progress, after, "{from:?}");
    }
    // The same unit keeps both and its attack, over a turret's target and over an attack
    // target another source gave.
    for from in [Some(armed(AimedAt::Turret(a))), Some(armed(scanned(a)))] {
        let mut progress = attacking(from);
        progress.set_attack_target(
            Some(AttackTarget::ordered(AttackAim::Enemy(a))),
            &mut loose.dues(),
        );
        assert_eq!(progress, attacking(Some(armed(attack(a)))), "{from:?}");
        assert_eq!(progress.attack_target(), Some(AttackAim::Enemy(a)));
        assert_eq!(progress.turret_target(), None);
        assert_eq!(progress.target_source(), Some(TargetSource::Order));
    }
    // No attack target ends an attack target with what it chose, and leaves a turret's.
    let mut progress = attacking(Some(armed(attack(a))));
    progress.set_attack_target(None, &mut loose.dues());
    assert_eq!(progress, ActionProgress::default());
    let mut progress = attacking(Some(armed(AimedAt::Turret(a))));
    progress.set_attack_target(None, &mut loose.dues());
    assert_eq!(progress, attacking(Some(armed(AimedAt::Turret(a)))));

    // A turret's target: none changes nothing of an attack target and ends a turret's; the
    // same one keeps what it chose, and another starts afresh.
    let mut progress = attacking(Some(armed(attack(a))));
    progress.set_turret_target(None, &mut loose.dues());
    assert_eq!(progress, attacking(Some(armed(attack(a)))));
    let mut progress = attacking(Some(armed(AimedAt::Turret(a))));
    progress.set_turret_target(Some(a), &mut loose.dues());
    assert_eq!(progress, attacking(Some(armed(AimedAt::Turret(a)))));
    assert_eq!(
        (progress.turret_target(), progress.aimed_at()),
        (Some(a), Some(AttackAim::Enemy(a)))
    );
    assert_eq!(
        (progress.attack_target(), progress.target_source()),
        (None, None)
    );
    progress.set_turret_target(Some(b), &mut loose.dues());
    let after = ActionProgress {
        underway: None,
        ..fresh(AimedAt::Turret(b))
    };
    assert_eq!(progress, after);
    progress.set_turret_target(None, &mut loose.dues());
    assert_eq!(progress, ActionProgress::default());

    // A weapon and a pre-attack are of the aim: each reads back, a spent pre-attack stays one,
    // and dropping the unit aimed at ends all three.
    let mut progress = attacking(Some(HeldAim::at(attack(a))));
    progress.choose_weapon(Some(2));
    progress.begin_pre_attack(3, Tick::new(7));
    progress.spend_pre_attack();
    let held = PreAttack {
        slot: 3,
        done_at: Tick::new(7),
        spent: true,
    };
    assert_eq!(
        (progress.weapon(), progress.pre_attack()),
        (Some(2), Some(held))
    );
    progress.end_pre_attack();
    assert_eq!((progress.weapon(), progress.pre_attack()), (Some(2), None));
    progress.drop_aimed(&mut loose.dues());
    assert_eq!(progress, ActionProgress::default());
    // With no aim, no weapon is none to choose, and the ends of a pre-attack end nothing.
    progress.choose_weapon(None);
    progress.spend_pre_attack();
    progress.end_pre_attack();
    assert_eq!(progress, ActionProgress::default());
}

#[test]
#[should_panic(expected = "a turret takes a target of its own while its unit has none")]
fn a_turret_takes_no_target_beside_an_attack_target() {
    let mut ids = IdAllocator::default();
    let [a, b] = [ids.allocate(), ids.allocate()];
    let mut progress = attacking(Some(armed(AimedAt::Attack(AttackTarget::ordered(
        AttackAim::Enemy(a),
    )))));
    progress.set_turret_target(Some(b), &mut LooseDues::default().dues());
}

#[test]
#[should_panic(expected = "a weapon is chosen against a target")]
fn a_weapon_is_chosen_only_against_a_target() {
    ActionProgress::default().choose_weapon(Some(0));
}

#[test]
#[should_panic(expected = "a pre-attack is at a target")]
fn a_pre_attack_begins_only_at_a_target() {
    ActionProgress::default().begin_pre_attack(0, Tick::new(1));
}

#[test]
#[should_panic(expected = "only an order under way approaches")]
fn only_an_order_under_way_approaches() {
    ActionProgress::default().approach();
}

#[test]
#[should_panic(expected = "only an order under way is scheduled")]
fn only_an_order_under_way_is_scheduled() {
    let mut loose = LooseDues::default();
    let started = StartedOrder {
        resolves_at: Tick::new(1),
        start: START,
        rank: Rank::FIRST,
    };
    ActionProgress::default().schedule(ActionTarget::None, started, &mut loose.dues());
}

#[test]
#[should_panic(expected = "only an order under way begins")]
fn only_an_order_under_way_begins() {
    let (book, action) = book_of(ActionKind::Cast, None, None);
    let mut loose = LooseDues::default();
    let checked = checked(&book, action);
    ActionProgress::default().begin(
        &checked,
        Vec3::ZERO,
        Tick::new(1),
        Ticks::ZERO,
        &mut loose.dues(),
    );
}

#[test]
#[should_panic(expected = "only a charge under way is released")]
fn only_a_charge_under_way_is_released() {
    ActionProgress::default().release(Tick::new(1), &mut LooseDues::default().dues());
}

#[test]
fn a_charge_resolves_as_it_is_released_or_full_with_the_share_it_charged() {
    let mut loose = LooseDues::default();
    // A charge of slot 0 from `since`, full at `full`, its order come again when `released`,
    // stepped at `now`: the share it starts with, none while it charges on.
    let mut charged = |since: u64, full: u64, released, now| {
        let (book, action) = book_of(ActionKind::Cast, None, Some(Ticks::new(full - since)));
        let mut progress = ActionProgress::default();
        progress.order(0, ActionTarget::None, &mut loose.dues());
        let checked = checked(&book, action);
        let (since, windup) = (Tick::new(since), Ticks::ZERO);
        progress.begin(&checked, Vec3::ZERO, since, windup, &mut loose.dues());
        let charging = InProgress::Charge {
            aim: SlotAim {
                slot: 0,
                target: ActionTarget::None,
            },
            origin: Vec3::ZERO,
            since,
            full: Tick::new(full),
            released: false,
            rank: Rank::FIRST,
        };
        assert_eq!(progress.in_progress(), Some(charging));
        if released {
            progress.order(0, ActionTarget::None, &mut loose.dues());
        }
        progress.release(Tick::new(now), &mut loose.dues());
        match progress.in_progress() {
            Some(InProgress::Charge { .. }) => None,
            Some(InProgress::Order {
                phase: OrderPhase::Started(started),
                ..
            }) => {
                assert_eq!(started.resolves_at, Tick::new(now));
                assert_eq!(started.rank, Rank::FIRST);
                started.start.charge
            }
            other => panic!("{other:?}"),
        }
    };
    // From tick 10, full at 40: released at 25, 15 of 30 ticks; unreleased, it charges on at 39
    // and is full at 40, and one released past its most holds no more than all of it.
    assert_eq!(charged(10, 40, true, 25), Some(Num::HALF));
    assert_eq!(charged(10, 40, false, 39), None);
    assert_eq!(charged(10, 40, false, 40), Some(Num::ONE));
    assert_eq!(charged(10, 40, true, 41), Some(Num::ONE));
    // From 10, full at 13, released at 11: a third, 2²⁴ ÷ 3 = 5,592,405.3 to the nearest.
    assert_eq!(charged(10, 13, true, 11), Some(Num::from_bits(5_592_405)));

    // An action that charges none winds up from its start, to resolve as its windup ends, at the
    // rank it was checked at.
    let (book, action) = book_of(ActionKind::Cast, None, None);
    let mut progress = ActionProgress::default();
    progress.order(0, ActionTarget::None, &mut loose.dues());
    let from = Vec3::from((3, 0, 0));
    let checked = checked(&book, action);
    progress.begin(
        &checked,
        from,
        Tick::new(10),
        Ticks::new(4),
        &mut loose.dues(),
    );
    let started = StartedOrder {
        resolves_at: Tick::new(14),
        start: ActionStart {
            origin: from,
            charge: None,
        },
        rank: Rank::FIRST,
    };
    let call = ActionCall {
        aim: SlotAim {
            slot: 0,
            target: ActionTarget::None,
        },
        start: started.start,
    };
    let due = |now| progress.in_progress()?.cast_due(Tick::new(now));
    let cast = DueCast {
        call,
        rank: Rank::FIRST,
    };
    assert_eq!([due(13), due(14)], [None, Some(cast)]);
}

/// The action `id` of `book` checked at its first rank, at no target.
fn checked(book: &ActionBook, id: ActionId) -> CheckedAction<'_> {
    let action = book.get(id).unwrap();
    CheckedAction {
        id,
        target: ActionTarget::None,
        action,
        rank: Rank::FIRST,
        values: *action.values(Rank::FIRST),
    }
}

/// A book of one action, a channel that ticks each `tick` ticks.
fn channel_book(tick: u64) -> (ActionBook, ActionId) {
    let rule = ChannelRule {
        duration: None,
        tick: Ticks::new(tick),
        damage_interrupts: false,
        windup_spread: None,
        wind_down: None,
    };
    book_of(ActionKind::Cast, Some(rule), None)
}

/// A book of one action of `kind`, of one rank that channels by `channel` and charges up to
/// `charge`.
fn book_of(
    kind: ActionKind,
    channel: Option<ChannelRule>,
    charge: Option<Ticks>,
) -> (ActionBook, ActionId) {
    let action = Action {
        package: PackageIndex::MODE,
        kind,
        passive: None,
        hold: None,
        when: None,
        aim: Aim::None,
        ranks: vec![RankValues {
            range: ActionRange::meters(Num::ZERO),
            min_range: None,
            clear_line: None,
            cooldown: Ticks::ZERO,
            cost: PoolCost::default(),
            windup: Ticks::ZERO,
            charges: None,
            toggle: None,
            channel,
            charge,
            resource_cost: CostRun::EMPTY,
        }],
        resource_costs: Box::default(),
        script: None,
        hooks: HookSet::default(),
        delivery: None,
        pays: None,
        cooldown: ActionCooldown::Unit(SlotCooling::default()),
    };
    let mut book = ActionBook::default();
    let id = book.push("action", action);
    (book, id)
}

#[test]
fn a_channel_steps_by_its_own_rule_and_ends_at_its_end() {
    let (book, action) = channel_book(3);
    let mut loose = LooseDues::default();
    let aim = SlotAim {
        slot: 0,
        target: ActionTarget::None,
    };
    let channel = |next, ends: Option<u64>| InProgress::Channel {
        aim,
        next: Tick::new(next),
        ends: ends.map(Tick::new),
        wind_down: None,
        start: START,
        action,
        rank: Rank::FIRST,
    };
    let call = ChannelCall {
        call: ActionCall { aim, start: START },
        action,
        rank: Rank::FIRST,
    };
    let of = |underway| ActionProgress {
        underway: Some(underway),
        ..ActionProgress::default()
    };
    let ticked = ChannelStep {
        interrupted: [None; 2],
        ticked: Some(call),
    };
    let idle = ChannelStep {
        interrupted: [None; 2],
        ticked: None,
    };

    // One whose tick and end are both tick 5 ticks once there and ends.
    let mut progress = of(channel(5, Some(5)));
    assert_eq!(
        progress.step_channel(Tick::new(4), &book, &mut loose.dues()),
        idle
    );
    assert_eq!(progress.in_progress(), Some(channel(5, Some(5))));
    assert_eq!(
        progress.step_channel(Tick::new(5), &book, &mut loose.dues()),
        ticked
    );
    assert_eq!(progress.in_progress(), None);
    // One with no end ticks at 5 and next 3 ticks later, as its rule says, at 8.
    let mut progress = of(channel(5, None));
    assert_eq!(
        progress.step_channel(Tick::new(5), &book, &mut loose.dues()),
        ticked
    );
    assert_eq!(progress.in_progress(), Some(channel(8, None)));
    assert_eq!(
        progress.step_channel(Tick::new(7), &book, &mut loose.dues()),
        idle
    );
    assert_eq!(
        progress.step_channel(Tick::new(8), &book, &mut loose.dues()),
        ticked
    );
    assert_eq!(progress.in_progress(), Some(channel(11, None)));
    // Cut, its call waits for the next step, which gives it once.
    progress.cut_channel(&mut loose.dues());
    assert_eq!(progress.in_progress(), None);
    let cut = ChannelStep {
        interrupted: [Some(call), None],
        ticked: None,
    };
    assert_eq!(
        progress.step_channel(Tick::new(9), &book, &mut loose.dues()),
        cut
    );
    assert_eq!(
        progress.step_channel(Tick::new(9), &book, &mut loose.dues()),
        idle
    );
    // An order of slot 1 cuts the channel of slot 0, and the channel it resolves to is cut
    // before the channels step, as its slot is emptied, its item's last use gone: both calls
    // wait, in the order they were cut, and neither is lost to the other.
    let other = SlotAim {
        slot: 1,
        target: ActionTarget::None,
    };
    let ordered = InProgress::Channel {
        aim: other,
        next: Tick::new(20),
        ends: None,
        wind_down: None,
        start: START,
        action,
        rank: Rank::FIRST,
    };
    let mut progress = of(channel(5, None));
    progress.order(1, ActionTarget::None, &mut loose.dues());
    progress.underway = Some(ordered);
    progress.slot_emptied(1, &mut loose.dues());
    assert_eq!(progress.in_progress(), None);
    assert!(progress.is_channel_due());
    let both = ChannelStep {
        interrupted: [Some(call), ordered.channel_call()],
        ticked: None,
    };
    let step = progress.step_channel(Tick::new(9), &book, &mut loose.dues());
    assert_eq!(step, both);
    assert!(!progress.is_channel_due());

    // A wind-down until tick 7 stays at 6 and ends at 7.
    let wind_down = InProgress::WindDown {
        slot: 0,
        until: Tick::new(7),
    };
    let mut progress = of(wind_down);
    assert_eq!(
        progress.step_channel(Tick::new(6), &book, &mut loose.dues()),
        idle
    );
    assert_eq!(progress.in_progress(), Some(wind_down));
    assert_eq!(
        progress.step_channel(Tick::new(7), &book, &mut loose.dues()),
        idle
    );
    assert_eq!(progress.in_progress(), None);
}

#[test]
fn each_slot_it_names_follows_its_units_slots() {
    let (_, action) = channel_book(3);
    let mut ids = IdAllocator::default();
    let target = ids.allocate();
    // An order of slot 1, the weapon of slot 0 chosen, a pre-attack of slot 2 and a cut channel
    // of slot 1.
    let aim = |slot| SlotAim {
        slot,
        target: ActionTarget::None,
    };
    let held = |order: Option<u8>, weapon, pre_attack, cut| ActionProgress {
        underway: order.map(|slot| InProgress::Order {
            aim: aim(slot),
            phase: OrderPhase::Ordered,
        }),
        aim: Some(HeldAim {
            at: AimedAt::Attack(AttackTarget::ordered(AttackAim::Enemy(target))),
            weapon,
            pre_attack: Some(PreAttack {
                slot: pre_attack,
                done_at: Tick::new(5),
                spent: false,
            }),
        }),
        interrupted: [
            Some(ChannelCall {
                call: ActionCall {
                    aim: aim(cut),
                    start: START,
                },
                action,
                rank: Rank::FIRST,
            }),
            None,
        ],
    };
    let start = held(Some(1), Some(0), 2, 1);

    // Two slots added at 1 move each slot from 1 on by 2.
    let mut progress = start;
    progress.slots_added(1, 2);
    assert_eq!(progress, held(Some(3), Some(0), 4, 3));
    // Slots 1 and 2 swapped: each of the two follows its slot.
    let mut progress = start;
    progress.slots_swapped(1, 2);
    assert_eq!(progress, held(Some(2), Some(0), 1, 2));
    // Slot 1 emptied ends its order and keeps the rest, the channel cut from it too; slot 0
    // emptied forgets the weapon chosen, and slot 2 the pre-attack.
    let mut loose = LooseDues::default();
    let mut progress = start;
    progress.slot_emptied(1, &mut loose.dues());
    assert_eq!(progress, held(None, Some(0), 2, 1));
    progress.slot_emptied(0, &mut loose.dues());
    assert_eq!(progress, held(None, None, 2, 1));
    progress.slot_emptied(2, &mut loose.dues());
    let mut bare = held(None, None, 2, 1);
    bare.aim = Some(HeldAim::at(AimedAt::Attack(AttackTarget::ordered(
        AttackAim::Enemy(target),
    ))));
    assert_eq!(progress, bare);
}

#[test]
fn an_attack_keeps_its_start_which_a_restore_holds_no_later_than_its_resolve() {
    let (book, weapon) = book_of(ActionKind::Attack, None, None);
    let slots = ActionSlots::new([(weapon, SlotKind::new(0), Some(Rank::FIRST))]);
    let mut ids = IdAllocator::default();
    let target = ids.allocate();
    let mut loose = LooseDues::default();
    let mut progress = ActionProgress::default();
    progress.set_attack_target(
        Some(AttackTarget::ordered(AttackAim::Enemy(target))),
        &mut loose.dues(),
    );
    progress.schedule_attack(0, Tick::new(4)..=Tick::new(9), &mut loose.dues());
    let attack = |started, resolves_at| InProgress::Attack {
        slot: 0,
        target: AttackAim::Enemy(target),
        started: Tick::new(started),
        resolves_at: Tick::new(resolves_at),
    };
    assert_eq!(progress.in_progress(), Some(attack(4, 9)));
    assert_eq!(attack(4, 9).started(), Some(Tick::new(4)));
    assert_eq!(attack(4, 9).resolves_at(), Some(Tick::new(9)));
    // Whatever its weapon's windup, none here: a start up to its resolve restores, one past it
    // does not.
    let fits = |started, resolves_at| {
        let held = ActionProgress {
            underway: Some(attack(started, resolves_at)),
            ..progress
        };
        held.fits(&slots, &book)
    };
    assert_eq!([fits(4, 9), fits(9, 9), fits(10, 9)], [true, true, false]);

    // An aim at the ground restores at a point within the world's bound, and its attack in its
    // windup with it; one past the bound does not, in the aim or in the attack.
    let mut ground = |x: Num| {
        let aim = AttackAim::Ground(Vec3::new(x, Num::ZERO, Num::ZERO));
        let mut progress = ActionProgress::default();
        progress.set_attack_target(Some(AttackTarget::ordered(aim)), &mut loose.dues());
        let aimed = progress.fits(&slots, &book);
        progress.schedule_attack(0, Tick::new(4)..=Tick::new(9), &mut loose.dues());
        [aimed, progress.fits(&slots, &book)]
    };
    let past = Vec3::BOUND + Num::EPSILON;
    assert_eq!(
        [ground(Vec3::BOUND), ground(past)],
        [[true, true], [false, false]]
    );
}

#[test]
#[should_panic(expected = "an attack resolves after it starts")]
fn an_attack_is_scheduled_only_from_its_start_on() {
    let mut loose = LooseDues::default();
    let mut progress = ActionProgress::default();
    let target = IdAllocator::default().allocate();
    progress.set_attack_target(
        Some(AttackTarget::ordered(AttackAim::Enemy(target))),
        &mut loose.dues(),
    );
    progress.schedule_attack(0, Tick::new(3)..=Tick::new(2), &mut loose.dues());
}
