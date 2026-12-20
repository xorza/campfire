//! The guard of `orders` (04-capabilities/control.md, A guard is a standing order at a point).

use campfire_abilities::{Abilities, CastData};
use campfire_actions::{ActionData, EffectTo, Targeting};
use campfire_capabilities::internals::AbilitiesFixtures;
use campfire_declarations::ById;
use campfire_units::StatusTags;
use campfire_values::Number;
use campfire_vision::Watch;

use crate::abilities::effect;

use super::*;

/// The capabilities of a guard's match: an orders match's, and vision, whose watch a guard's
/// ranges scale.
const GUARDED: [Capability; 5] = [
    Capability::Stats,
    Capability::Combat,
    Capability::Navigation,
    Capability::Vision,
    Capability::Orders,
];

/// The capabilities of a sweep's match: a guard's, and abilities, whose cast sweeps.
const SWEPT: [Capability; 6] = [
    Capability::Stats,
    Capability::Combat,
    Capability::Navigation,
    Capability::Vision,
    Capability::Orders,
    Capability::Abilities,
];

/// A guard's match: a guard of team 0 at the origin, walking a meter a tick, of a watch of 2 m and a
/// weapon of 1 m that deals nothing, so its target lives, scanning each 100 ms for enemies, and
/// enemy dummies of team 1. With `[guard]`, its inner range is 2 watches, 4 m, its outer 3, 6 m,
/// it chases 300 ms, 9 ticks at the tests' 30 a second, and scans each 100 ms, 3 ticks, at its
/// point and each 200 ms, 6 ticks, on its way back.
#[derive(Debug)]
struct Post {
    game: Match,
    guard: StableId,
    dummy: UnitType,
    enemies: Vec<StableId>,
}

/// A guard's match's books and types, before a unit stands.
#[derive(Debug)]
struct Books {
    game: Match,
    guard: UnitType,
    dummy: UnitType,
}

impl Books {
    fn load(guarded: bool, watch: bool) -> Self {
        let mut game = Match::builder(&GUARDED).players(2).build();
        Combat::load_weapon_stats(&mut game);
        if guarded {
            Orders::load_guard(&mut game, [Num::int(2), Num::int(3)], [300, 100, 200]);
        }
        let guard = armed(&mut game, combatant(100, 1, 1, 5, 0), Some(meter()));
        if watch {
            Units::give_type(&mut game, guard, Watch::new(Num::int(2)).unwrap());
        }
        Orders::load_acquire(&mut game, guard, 100, &["enemies"]);
        let dummy = armed(&mut game, still_target(100), None);
        Self { game, guard, dummy }
    }
}

impl Post {
    fn place(guarded: bool, watch: bool, enemies: &[(i32, i32, i32)]) -> Self {
        let Books {
            mut game,
            guard,
            dummy,
        } = Books::load(guarded, watch);
        let guard = Spawn::of(guard, (0, 0, 0))
            .team(Team::new(0))
            .owner(PlayerSlot::new(0))
            .place(&mut game);
        let enemies = enemies
            .iter()
            .map(|&at| Spawn::of(dummy, at).team(Team::new(1)).place(&mut game))
            .collect();
        Self {
            game,
            guard,
            dummy,
            enemies,
        }
    }

    /// Orders `units` to guard the origin, taking `targets`, in the next tick.
    fn order(&mut self, units: &[StableId], targets: GuardTargets) {
        let directive = OrdersDirective::Guard {
            at: GroundPoint {
                x: Num::ZERO,
                z: Num::ZERO,
            },
            targets,
        };
        self.game
            .step_with(&[(PlayerSlot::new(0), &order_to(units, directive))]);
    }

    fn target(&self) -> Option<StableId> {
        self.game
            .part::<ActionProgress>(self.guard)
            .attack_target()
            .and_then(AttackAim::unit)
    }

    fn phase(&self) -> Option<GuardPhase> {
        self.game
            .part::<Guard>(self.guard)
            .post()
            .map(|post| post.phase)
    }

    fn x(&self) -> Num {
        self.game.part::<Position>(self.guard).get().x
    }
}

const fn watching(next_scan: u64) -> GuardPhase {
    GuardPhase::Watching {
        next_scan: Tick::new(next_scan),
    }
}

const fn chasing(until: u64) -> GuardPhase {
    GuardPhase::Chasing {
        until: Tick::new(until),
    }
}

#[test]
fn a_guard_chases_an_enemy_of_its_inner_range_to_its_outer_range_or_its_time() {
    // Ordered in tick 0, the guard walks to its point, where it stands, scanning at once and then
    // each return's 6 ticks: the enemy at 6 m lies past the inner 4 m, so it next scans in tick 6.
    // The enemy steps to 3 m before tick 3, and the scan of tick 6 takes it, the chase ending 9
    // ticks on, in tick 15; each tick it lies within 4 m puts the end off, to 10 + 9 = 19. At 5 m
    // from tick 11 it lies between the ranges, so the guard follows it to 4 m and gives up in tick
    // 19, walks back, at the origin from tick 22, and scans 6 ticks on, in tick 25, then each 3
    // ticks as it stands. The enemy back at 3 m before tick 31 is taken in that tick's scan, until
    // 40, put off each tick to 35 + 9 = 44; past the outer 6 m, at 7 m from tick 36, it is
    // dropped in that tick, and the guard scans next in 36 + 6 = 42, then 42 + 3 = 45, where it
    // takes the enemy back at 3 m, until 54.
    let mut post = Post::place(true, true, &[(6, 0, 0)]);
    let enemy = post.enemies[0];
    post.order(&[post.guard], GuardTargets::All);
    let mut trace = vec![(0, post.target(), post.phase())];
    let mut x = Vec::new();
    while post.game.now().get() <= 45 {
        let tick = post.game.now().get();
        let to = match tick {
            3 | 31 => Some((3, 0, 0)),
            11 => Some((5, 0, 0)),
            36 => Some((7, 0, 0)),
            43 => Some((3, 0, 0)),
            _ => None,
        };
        if let Some(to) = to {
            *post.game.part_mut::<Position>(enemy) = Position::from(to);
        }
        post.game.steps(1);
        let line = (tick, post.target(), post.phase());
        if trace
            .last()
            .is_none_or(|last| (last.1, last.2) != (line.1, line.2))
        {
            trace.push(line);
        }
        x.push(post.x());
    }
    let taken = Some(enemy);
    assert_eq!(
        trace,
        [
            (0, None, Some(watching(6))),
            (6, taken, Some(chasing(15))),
            (7, taken, Some(chasing(16))),
            (8, taken, Some(chasing(17))),
            (9, taken, Some(chasing(18))),
            (10, taken, Some(chasing(19))),
            (19, None, Some(watching(25))),
            (25, None, Some(watching(28))),
            (28, None, Some(watching(31))),
            (31, taken, Some(chasing(40))),
            (32, taken, Some(chasing(41))),
            (33, taken, Some(chasing(42))),
            (34, taken, Some(chasing(43))),
            (35, taken, Some(chasing(44))),
            (36, None, Some(watching(42))),
            (42, None, Some(watching(45))),
            (45, taken, Some(chasing(54))),
        ]
    );
    // A restore in the chase holds the guard, which is due in each tick of it as before: the
    // enemy past the outer range in tick 46 is dropped there by both.
    let mut restored = Books::load(true, true).game;
    Release::restore_into(&post.game, &mut restored);
    assert_eq!(
        restored.part::<Guard>(post.guard),
        post.game.part::<Guard>(post.guard)
    );
    for game in [&mut post.game, &mut restored] {
        *game.part_mut::<Position>(enemy) = Position::from((7, 0, 0));
        game.steps(1);
    }
    assert_eq!(post.phase(), Some(watching(52)));
    assert_eq!(
        restored.part::<Guard>(post.guard),
        post.game.part::<Guard>(post.guard)
    );
    // `x[i]` is after tick `i + 1`: a meter a tick out to 1 m of the enemy at 3 m by tick 7, and
    // of the one at 5 m by tick 12, held at 4 m to tick 18, then back to the origin by tick 22.
    let at = |tick: usize| x[tick - 1];
    assert_eq!(
        [at(6), at(7), at(11), at(12), at(18), at(19), at(22)],
        [1, 2, 3, 4, 4, 3, 0].map(Num::int)
    );
}

#[test]
fn a_guard_of_air_targets_passes_over_a_ground_unit_for_a_flier() {
    // A tank at 2 m and a helicopter, of the `air_target` tag, at 3 m, both within the inner 4 m
    // and out of the weapon's reach, so the idle scan takes neither: a guard of every target takes
    // the nearer tank, one of air targets the helicopter.
    let taken = [GuardTargets::All, GuardTargets::Air].map(|targets| {
        let mut post = Post::place(true, true, &[(2, 0, 0), (3, 0, 0)]);
        *post.game.part_mut::<StatusTags>(post.enemies[1]) =
            StatusTags::from([Navigation::AIR_TARGET]);
        post.game.steps(1);
        assert_eq!(post.target(), None);
        post.order(&[post.guard], targets);
        post.enemies
            .iter()
            .position(|&enemy| Some(enemy) == post.target())
    });
    assert_eq!(taken, [Some(0), Some(1)]);
}

#[test]
fn a_guard_ranks_its_enemies_by_its_set_of_priorities() {
    // Of a set in which the dummies' type takes 0 and the rest 1, a guard passes over the enemy
    // dummy at 2 m for an enemy of its own type at 3 m, both within the inner 4 m and out of the
    // weapon's reach, so the idle scan takes neither (04-capabilities/control.md, A unit may rank
    // its targets by a set of priorities).
    let mut post = Post::place(true, true, &[(2, 0, 0)]);
    let guard_type = *post.game.part::<UnitType>(post.guard);
    let other = Spawn::of(guard_type, (3, 0, 0))
        .team(Team::new(1))
        .place(&mut post.game);
    let set = PrioritySetId::from_int(0).unwrap();
    Orders::load_priorities(&mut post.game, set, 1, &[(post.dummy, 0)]);
    post.game.insert_parts(post.guard, TargetPriorities(set));
    post.game.steps(1);
    assert_eq!(post.target(), None);
    post.order(&[post.guard], GuardTargets::All);
    assert_eq!(post.target(), Some(other));
}

#[test]
fn a_guard_drops_for_a_mode_of_none_or_a_still_unit_and_any_other_order() {
    let mut post = Post::place(false, true, &[]);
    post.order(&[post.guard], GuardTargets::All);
    assert_eq!(dropped(&post.game), [(None, OrderDropCause::NoRule)]);
    let mut still = Post::place(true, true, &[]);
    let dummy = Spawn::of(still.dummy, (2, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut still.game);
    still.order(&[dummy], GuardTargets::All);
    assert_eq!(
        dropped(&still.game),
        [(Some(dummy), OrderDropCause::NoWalker)]
    );
    // A move drops the guard; the guard's index forgets its unit at its next scan.
    let mut moved = Post::place(true, true, &[]);
    moved.order(&[moved.guard], GuardTargets::All);
    assert_eq!(moved.phase(), Some(watching(6)));
    let directive = OrdersDirective::Move {
        to: GroundPoint {
            x: Num::int(3),
            z: Num::ZERO,
        },
    };
    moved
        .game
        .step_with(&[(PlayerSlot::new(0), &order_to(&[moved.guard], directive))]);
    assert_eq!(moved.phase(), None);
    moved.game.steps(6);
    assert_eq!(moved.x(), Num::int(3));
}

#[test]
fn a_guard_of_a_unit_with_no_watch_or_no_scan_walks_to_its_point_and_keeps_none() {
    // Beside a guard of both, each ordered from the origin to x = 3: all walk there, a meter a
    // tick, and the guard of both alone keeps its post and takes the enemy at 5 m.
    let Books {
        mut game,
        guard: whole,
        dummy,
    } = Books::load(true, true);
    let blind = armed(&mut game, combatant(100, 1, 1, 5, 0), Some(meter()));
    Orders::load_acquire(&mut game, blind, 100, &["enemies"]);
    let idle = armed(&mut game, combatant(100, 1, 1, 5, 0), Some(meter()));
    Units::give_type(&mut game, idle, Watch::new(Num::int(2)).unwrap());
    let units = [(whole, 0), (blind, 2), (idle, 4)].map(|(unit_type, z)| {
        Spawn::of(unit_type, (0, 0, z))
            .team(Team::new(0))
            .owner(PlayerSlot::new(0))
            .place(&mut game)
    });
    let at = GroundPoint {
        x: Num::int(3),
        z: Num::int(2),
    };
    let targets = GuardTargets::All;
    let directive = OrdersDirective::Guard { at, targets };
    game.step_with(&[(PlayerSlot::new(0), &order_to(&units, directive))]);
    assert_eq!(dropped(&game), []);
    let posts = units.map(|unit| {
        let post = game.try_part::<Guard>(unit).and_then(|guard| guard.post());
        post.map(|post| post.at.x)
    });
    assert_eq!(posts, [Some(Num::int(3)), None, None]);
    let enemy = Spawn::of(dummy, (5, 0, 2))
        .team(Team::new(1))
        .place(&mut game);
    game.steps(12);
    let taken = units.map(|unit| game.part::<ActionProgress>(unit).attack_target());
    assert_eq!(
        taken.map(|aim| aim.and_then(AttackAim::unit)),
        [Some(enemy), None, None]
    );
    assert_eq!(game.part::<Position>(units[1]).get().x, Num::int(3));
}

#[test]
fn a_sweep_takes_what_lies_within_its_reach_of_its_point_and_ends_back_there_once_clear() {
    // A guard of a watch of 5 m, of no `[guard]`, casts a sweep of 4 m about x = 10, scanning each
    // 100 ms, 3 ticks; an enemy stands at x = 13, within the reach, and one at x = 15, past it.
    let mut game = Abilities::match_of(ScriptLimits::ROOMY, &SWEPT);
    Combat::load_weapon_stats(&mut game);
    let sweep = SweepEffectData {
        reach: Num::int(4),
        scan_ms: Number::Value(Scalar::Int(100)),
    };
    let data = ActionData {
        on_resolve: vec![effect(Box::new(sweep), EffectTo::Reached)],
        ..ActionData::of(Targeting::Point, CastData::default())
    };
    let sweeping = Abilities::load_weapon(&mut game, "sweep", &data);
    let guard = armed(&mut game, combatant(100, 1, 1, 5, 100), Some(meter()));
    Units::give_type(&mut game, guard, Watch::new(Num::int(5)).unwrap());
    Orders::load_acquire(&mut game, guard, 100, &["enemies"]);
    let weapon = game
        .resource::<ById<UnitType, ActionSlots>>()
        .get(guard)
        .unwrap();
    let weapon = weapon.slot(0).unwrap().action.unwrap();
    let slots = [sweeping, weapon].map(|action| (action, SlotKind::new(0), Some(Rank::FIRST)));
    let dummy = armed(&mut game, still_target(100), None);
    let guard = Spawn::of(guard, (0, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .parts(TimedSlots::new(ActionSlots::new(slots)))
        .place(&mut game);
    let enemies = [13, 15].map(|x| {
        Spawn::of(dummy, (x, 0, 0))
            .team(Team::new(1))
            .place(&mut game)
    });
    game.steps(1);
    Abilities::cast(
        &mut game,
        guard,
        ActionTarget::Point(Vec3::from((10, 0, 0))),
    );
    let read = |game: &Match| {
        let target = game
            .part::<ActionProgress>(guard)
            .attack_target()
            .and_then(AttackAim::unit);
        let phase = game.part::<Guard>(guard).post().map(|post| post.phase);
        (target, phase)
    };
    let mut trace = vec![(1, read(&game))];
    let mut x = Vec::new();
    while game.now().get() <= 20 {
        let tick = game.now().get();
        game.steps(1);
        let (target, phase) = read(&game);
        let last = trace.last().unwrap().1;
        let kind = |phase: Option<GuardPhase>| {
            phase.map(|phase| matches!(phase, GuardPhase::Chasing { .. }))
        };
        if (last.0, kind(last.1)) != (target, kind(phase)) {
            trace.push((tick, (target, phase)));
        }
        x.push(game.part::<Position>(guard).get().x);
    }
    // The cast of tick 1 gives the sweep, which first scans in tick 2, as the scan runs before
    // the cast resolves: it takes the enemy 3 m off its point, chasing it 3 ticks past each tick
    // it lies within the reach, and passes over the one 5 m off. A meter a tick, the guard stands
    // within its weapon's meter from tick 13 and kills the enemy, which it drops in tick 16, and
    // walks back, at its point from tick 17; the scan of tick 19, 3 ticks on, finds nothing with
    // it standing there, and the sweep ends.
    let [near, far] = enemies;
    assert_eq!(
        trace,
        [
            (1, (None, Some(watching(1)))),
            (2, (Some(near), Some(chasing(5)))),
            (16, (None, Some(watching(19)))),
            (19, (None, None)),
        ]
    );
    // `x[i]` is after tick `i + 2`.
    let at = |tick: usize| x[tick - 2];
    assert_eq!(
        [at(2), at(13), at(15), at(16), at(17), at(20)],
        [1, 12, 12, 11, 10, 10].map(Num::int)
    );
    let dead = [near, far].map(|enemy| game.entity(game.unit_entity(enemy)).contains::<Dead>());
    assert_eq!(dead, [true, false]);
}

#[test]
fn a_guard_of_a_region_stands_at_its_middle_and_takes_what_stands_anywhere_in_it() {
    // The region reaches from (8, -6) to (20, 6), its middle (14, 0) and its corners √72, 8.49 m,
    // from it, past the outer 6 m. Ordered in tick 0 from the origin, the guard passes over the
    // enemy at (5, 4), nearer it and outside, for the one at (19, 4), 6.4 m off the middle, past
    // the inner 4 m, whose chase so ends 9 ticks on, unextended. It scans on its way back 6 ticks
    // later, and takes it again until 24. At (22, 0) from tick 16 that one is outside, and 8 m off,
    // so the chase holds it to its end, and the scans after, each 6 ticks on the way back, still on it
    // at 30, and 3 at its post, find none.
    let mut post = Post::place(true, true, &[(5, 0, 4), (19, 0, 4)]);
    let inside = post.enemies[1];
    let region = RegionId::new(0);
    let regions = RegionBook::new(vec![block([8, -6], [20, 6])]);
    post.game.insert_resource(regions.clone());
    let directive = OrdersDirective::GuardRegion {
        region,
        targets: GuardTargets::All,
    };
    let order = order_to(&[post.guard], directive);
    post.game.step_with(&[(PlayerSlot::new(0), &order)]);
    let mut trace = vec![(0, post.target(), post.phase())];
    while post.game.now().get() <= 40 {
        let tick = post.game.now().get();
        if tick == 16 {
            *post.game.part_mut::<Position>(inside) = Position::from((22, 0, 0));
        }
        post.game.steps(1);
        let line = (tick, post.target(), post.phase());
        if trace
            .last()
            .is_none_or(|last| (last.1, last.2) != (line.1, line.2))
        {
            trace.push(line);
        }
    }
    let taken = Some(inside);
    assert_eq!(
        trace,
        [
            (0, taken, Some(chasing(9))),
            (9, None, Some(watching(15))),
            (15, taken, Some(chasing(24))),
            (24, None, Some(watching(30))),
            (30, None, Some(watching(36))),
            (36, None, Some(watching(39))),
            (39, None, Some(watching(42))),
        ]
    );
    assert_eq!(
        post.game.part::<Position>(post.guard).get(),
        Vec3::from((14, 0, 0))
    );
    // A restore keeps the region a guard is of, and refuses one past the map's.
    let mut restored = Books::load(true, true).game;
    restored.insert_resource(regions);
    Release::restore_into(&post.game, &mut restored);
    assert_eq!(
        restored.part::<Guard>(post.guard),
        post.game.part::<Guard>(post.guard)
    );
}
