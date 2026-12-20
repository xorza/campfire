//! The hunt of `orders` (04-capabilities/control.md, A hunt seeks the nearest enemy anywhere).

use campfire_math::Distance;
use campfire_navigation::{Party, PartyKey};
use campfire_sim::SnapshotError;
use campfire_units::StatusTags;
use campfire_vision::Sight;

use super::*;

/// The capabilities of a hunt's match: an orders match's, and vision, whose sight shows a hiding
/// unit.
const HUNTED: [Capability; 5] = [
    Capability::Stats,
    Capability::Combat,
    Capability::Navigation,
    Capability::Vision,
    Capability::Orders,
];

/// A hunt's match, on a vision grid of 100 m: with `[hunt]` of a seek each 200 ms, 6 ticks at the tests' 30 a second, a
/// hunter of team 0 at the origin, walking a meter a tick, of sight 2 m and a weapon of 1 m that
/// deals nothing, so its target lives, scanning each 100 ms for enemies, a dummy of team 0 that
/// does not scan, and enemy dummies of team 1 at `enemies`.
#[derive(Debug)]
struct Hunters {
    game: Match,
    hunter: StableId,
    dummy: StableId,
    enemies: Vec<StableId>,
}

impl Hunters {
    fn place(hunts: bool, enemies: &[(i32, i32, i32)]) -> Self {
        let Books {
            mut game,
            hunter,
            dummy,
        } = Books::load(hunts);
        let hunter = Spawn::of(hunter, (0, 0, 0))
            .team(Team::new(0))
            .owner(PlayerSlot::new(0))
            .place(&mut game);
        let dummy_type = dummy;
        let dummy = Spawn::of(dummy, (0, 0, 4))
            .team(Team::new(0))
            .owner(PlayerSlot::new(0))
            .place(&mut game);
        let enemies = enemies
            .iter()
            .map(|&at| {
                Spawn::of(dummy_type, at)
                    .team(Team::new(1))
                    .place(&mut game)
            })
            .collect();
        Self {
            game,
            hunter,
            dummy,
            enemies,
        }
    }

    /// Orders `units` to hunt in the next tick.
    fn hunt(&mut self, units: &[StableId]) {
        self.order(units, OrdersDirective::Hunt);
    }

    fn order(&mut self, units: &[StableId], directive: OrdersDirective) {
        self.game
            .step_with(&[(PlayerSlot::new(0), &order_to(units, directive))]);
    }

    fn target(&self) -> Option<StableId> {
        self.game
            .part::<ActionProgress>(self.hunter)
            .attack_target()
            .and_then(AttackAim::unit)
    }

    fn next_seek(&self) -> Option<Tick> {
        let seeking = self.game.part::<Hunt>(self.hunter).seeking();
        seeking.map(|seeking| seeking.next)
    }
}

/// A hunt's match's books and types, before a unit stands.
#[derive(Debug)]
struct Books {
    game: Match,
    hunter: UnitType,
    dummy: UnitType,
}

impl Books {
    fn load(hunts: bool) -> Self {
        let mut game = Match::builder(&HUNTED).players(2).build();
        Combat::load_weapon_stats(&mut game);
        let bounds = Bounds::new([Num::int(-50); 2], [Num::int(50); 2]).unwrap();
        Vision::load_grid(&mut game, Grid::new(Num::ONE, bounds).unwrap(), &[], 2);
        if hunts {
            Orders::load_hunt(&mut game, 200);
        }
        let hunter = armed(&mut game, combatant(100, 1, 1, 5, 0), Some(meter()));
        Units::give_type(&mut game, hunter, Sight::new(Num::int(2)).unwrap());
        Orders::load_acquire(&mut game, hunter, 100, &["enemies"]);
        let dummy = armed(&mut game, still_target(100), Some(meter()));
        Self {
            game,
            hunter,
            dummy,
        }
    }
}

#[test]
fn a_hunt_takes_the_nearest_enemy_anywhere_at_each_seek_but_one_hiding_unseen() {
    // Ordered in tick 0, the hunter seeks at once: the enemy at 3 m hides, unseen past the
    // hunter's sight of 2 m, so it takes the one at 30 m, unseen too, and seeks next in tick 6.
    // The enemy at 3 m stops hiding in tick 2, and the hunter, a meter a tick towards the far one
    // from tick 1, stands at -5 m in tick 6, where the near one, 8 m off, is nearer than the far
    // one, 25 m off, and the seek takes it. Set at 40 m in tick 8, it is the farther in the seek of
    // tick 12, which takes the far one back.
    let mut hunters = Hunters::place(true, &[(3, 0, 0), (-30, 0, 0)]);
    let [near, far] = [hunters.enemies[0], hunters.enemies[1]];
    *hunters.game.part_mut::<StatusTags>(near) = StatusTags::from([Vision::HIDING]);
    hunters.hunt(&[hunters.hunter]);
    let mut trace = vec![(0, hunters.target(), hunters.next_seek())];
    while hunters.game.now().get() <= 12 {
        let tick = hunters.game.now().get();
        match tick {
            2 => *hunters.game.part_mut::<StatusTags>(near) = StatusTags::default(),
            8 => *hunters.game.part_mut::<Position>(near) = Position::from((40, 0, 0)),
            _ => {}
        }
        hunters.game.steps(1);
        let line = (tick, hunters.target(), hunters.next_seek());
        if trace
            .last()
            .is_none_or(|last| (last.1, last.2) != (line.1, line.2))
        {
            trace.push(line);
        }
    }
    let seek = |tick| Some(Tick::new(tick));
    assert_eq!(
        trace,
        [
            (0, Some(far), seek(6)),
            (6, Some(near), seek(12)),
            (12, Some(far), seek(18)),
        ]
    );
    // A restore holds the hunt, which seeks again in tick 18 as before.
    let mut restored = Books::load(true).game;
    Release::restore_into(&hunters.game, &mut restored);
    assert_eq!(
        restored.part::<Hunt>(hunters.hunter),
        hunters.game.part::<Hunt>(hunters.hunter)
    );
    // A stop ends the hunt.
    hunters.game.step_with(&[(
        PlayerSlot::new(0),
        &order_to(&[hunters.hunter], OrdersDirective::Stop),
    )]);
    assert_eq!(hunters.next_seek(), None);
    assert_eq!(hunters.target(), None);
}

#[test]
fn a_hunt_ranks_its_enemies_by_its_set_of_priorities_which_a_restore_holds() {
    // Of the set 7, in which the dummies' type takes 0 and the rest 1, the hunter passes over the
    // enemy dummy at 3 m for an enemy of its own type at 30 m (04-capabilities/control.md, A unit
    // may rank its targets by a set of priorities).
    let mut hunters = Hunters::place(true, &[(3, 0, 0)]);
    let [hunter_type, dummy_type] =
        [hunters.hunter, hunters.dummy].map(|unit| *hunters.game.part::<UnitType>(unit));
    let other = Spawn::of(hunter_type, (-30, 0, 0))
        .team(Team::new(1))
        .place(&mut hunters.game);
    let set = PrioritySetId::from_int(7).unwrap();
    Orders::load_priorities(&mut hunters.game, set, 1, &[(dummy_type, 0)]);
    hunters
        .game
        .insert_parts(hunters.hunter, TargetPriorities(set));
    hunters.hunt(&[hunters.hunter]);
    assert_eq!(hunters.target(), Some(other));
    // A restore holds the sets and the hunter's.
    let mut restored = Books::load(true).game;
    Release::restore_into(&hunters.game, &mut restored);
    assert_eq!(
        restored.resource::<PrioritySets>(),
        hunters.game.resource::<PrioritySets>()
    );
    assert_eq!(
        restored.part::<TargetPriorities>(hunters.hunter),
        &TargetPriorities(set)
    );
}

#[test]
fn a_hunt_of_a_region_takes_only_what_stands_in_it_and_ends_once_none_does() {
    // The region reaches from -40 to -20 m: ordered in tick 0, the hunter passes over the enemy at
    // 3 m, which a hunt of the whole map takes first, for the nearest in the region, at -30 m, and
    // once that one is gone, for the one at -34 m at the seek of tick 6. That one steps out in tick
    // 8, so the seek of tick 12 finds none, and the hunt ends with its target.
    let mut hunters = Hunters::place(true, &[(3, 0, 0), (-30, 0, 0), (-34, 0, 0)]);
    let region = RegionId::new(0);
    hunters
        .game
        .insert_resource(RegionBook::new(vec![block([-40, -10], [-20, 10])]));
    let [_, first, second] = hunters.enemies[..] else {
        unreachable!("three enemies")
    };
    hunters.order(&[hunters.hunter], OrdersDirective::HuntRegion { region });
    let mut trace = vec![(hunters.target(), hunters.next_seek())];
    while hunters.game.now().get() <= 12 {
        match hunters.game.now().get() {
            2 => {
                let entity = hunters.game.unit_entity(first);
                hunters.game.despawn(entity);
            }
            8 => *hunters.game.part_mut::<Position>(second) = Position::from((-41, 0, 0)),
            _ => {}
        }
        hunters.game.steps(1);
        if hunters.game.now().get() % 6 == 1 {
            trace.push((hunters.target(), hunters.next_seek()));
        }
    }
    let seek = |tick| Some(Tick::new(tick));
    assert_eq!(
        trace,
        [
            (Some(first), seek(6)),
            (Some(second), seek(12)),
            (None, None)
        ]
    );
    // A region past the map's drops the order.
    let region = RegionId::new(1);
    hunters.order(&[hunters.hunter], OrdersDirective::HuntRegion { region });
    assert_eq!(dropped(&hunters.game), [(None, OrderDropCause::NoRegion)]);
    assert_eq!(hunters.next_seek(), None);
}

#[test]
fn a_hunt_is_dropped_in_a_mode_of_no_hunt_and_by_a_unit_of_no_scan() {
    // With no `[hunt]`, the order drops for the mode as a whole; with it, the dummy, which walks
    // but does not scan, drops it, and the hunter takes it.
    let mut hunters = Hunters::place(false, &[(3, 0, 0)]);
    hunters.hunt(&[hunters.hunter]);
    assert_eq!(dropped(&hunters.game), [(None, OrderDropCause::NoRule)]);
    assert_eq!(hunters.next_seek(), None);
    let mut hunters = Hunters::place(true, &[(3, 0, 0)]);
    hunters.hunt(&[hunters.hunter, hunters.dummy]);
    let drops = hunters.game.resource::<DroppedOrders<OrderDropCause>>();
    let drops: Vec<_> = drops
        .iter()
        .map(|drop| (drop.unit, drop.cause, drop.untaken))
        .collect();
    assert_eq!(
        drops,
        [(Some(hunters.dummy), OrderDropCause::NoScan, false)]
    );
    assert_eq!(hunters.next_seek(), Some(Tick::new(6)));
}

#[test]
fn a_restore_refuses_a_held_order_whose_parts_it_would_refuse_as_given() {
    // The hunt's match keeps hunts but no guard and no wander, its map has one region, and its
    // bounds reach 50 m; the hunter has one slot, its weapon's. Each order its parts would hold
    // restores, and each they would refuse is refused by the held order's name, before the
    // wind-down gives it.
    let start = || {
        let mut game = Books::load(true).game;
        game.insert_resource(RegionBook::new(vec![block([-40, -10], [-20, 10])]));
        game
    };
    let mut hunters = Hunters::place(true, &[]);
    hunters
        .game
        .insert_resource(RegionBook::new(vec![block([-40, -10], [-20, 10])]));
    let hunter = hunters.hunter;
    let slots = hunters.game.part::<ActionSlots>(hunter).len();
    assert_eq!(slots, 1);
    let past = Vec3::new(Vec3::BOUND + Num::ONE, Num::ZERO, Num::ZERO);
    let party = |goal| {
        Some(Party {
            key: PartyKey::Spawn(hunter),
            goal,
        })
    };
    let guard = |span| UnitOrder::Guard {
        x: Num::ZERO,
        z: Num::ZERO,
        targets: GuardTargets::All,
        span,
    };
    let sweep = |scan| {
        GuardSpan::Sweep(GuardSweep {
            reach: Distance::new(Num::ONE).unwrap(),
            scan,
        })
    };
    let walk = |party| UnitOrder::Move {
        x: Num::ZERO,
        z: Num::ZERO,
        party,
        pace: None,
    };
    let cases = [
        (UnitOrder::Stop, true),
        (UnitOrder::Hunt { region: None }, true),
        (
            UnitOrder::Hunt {
                region: Some(RegionId::new(0)),
            },
            true,
        ),
        (
            UnitOrder::Hunt {
                region: Some(RegionId::new(1)),
            },
            false,
        ),
        (guard(sweep(Ticks::ONE)), true),
        (guard(sweep(Ticks::ZERO)), false),
        (guard(GuardSpan::Ranges), false),
        (guard(GuardSpan::Region(RegionId::new(0))), false),
        (UnitOrder::Wander, false),
        (walk(party(Vec3::ZERO)), true),
        (walk(party(past)), false),
        (
            UnitOrder::Attack {
                aim: AttackAim::Ground(Vec3::ZERO),
            },
            true,
        ),
        (
            UnitOrder::Attack {
                aim: AttackAim::Ground(past),
            },
            false,
        ),
        (
            UnitOrder::Slot {
                slot: 0,
                target: ActionTarget::Point(Vec3::ZERO),
            },
            true,
        ),
        (
            UnitOrder::Slot {
                slot: 0,
                target: ActionTarget::Point(past),
            },
            false,
        ),
        (
            UnitOrder::Slot {
                slot: 1,
                target: ActionTarget::None,
            },
            false,
        ),
    ];
    let refused = SnapshotError::Invalid {
        ty: HeldOrder::NAME,
        id: Some(hunter),
    };
    for (order, holds) in cases {
        hunters.game.insert_parts(hunter, HeldOrder::holding(order));
        let refusal = Release::refusal_into(&hunters.game, &mut start());
        assert_eq!(refusal, (!holds).then(|| refused.clone()), "{order:?}");
    }
}
