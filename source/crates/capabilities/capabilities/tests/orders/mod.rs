use std::num::NonZeroU64;

use bevy_ecs::change_detection::DetectChanges;
use campfire_actions::{
    ActionBook, ActionProgress, ActionRange, ActionSlots, ActionTarget, AttackTarget, InProgress,
    OrderPhase, ProgressDues, SlotAim, SlotKind, SlotsMut, TimedSlots,
};
use campfire_capabilities::{Directive, Match, Order, OrderPayloads, Release};
use campfire_codec::Binary;
use campfire_combat::internals::Armed;
use campfire_combat::internals::TestWeapon;
use campfire_combat::{Combat, OnDeath, Respawn};
use campfire_common::{PlayerSlot, Tick, Ticks};
use campfire_declarations::MatchFacts;
use campfire_declarations::Role;
use campfire_declarations::internals::BookLoad;
use campfire_geometry::{Bounds, Grid};
use campfire_math::{Num, Vec3};
use campfire_mode::Mode;
use campfire_names::{Filter, TagNames};
use campfire_navigation::{
    Navigation, OnPath, PathArrival, PathArrivals, PathEnd, PathWalk, PathWalker, Paths, Route,
    RoutePlanner, Walker, WalkerOnPath,
};
use campfire_orders::*;
use campfire_players::{
    CommandedUnits, DroppedOrder, DroppedOrders, OrderUnits, OutOfPlay, Players, PlayersWorld,
    Selecting,
};
use campfire_production::Production;
use campfire_script::{
    ApiError, CapabilityRefusal, FailureKind, ScriptFailures, ScriptLimits, ScriptLimitsData,
};
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{
    Addressee, Capability, Command, IdAllocator, Position, SimComponent, SimTick, StableId,
    Unpredicted, UnreadCause, UnreadCommand,
};
use campfire_stats::Stats;
use campfire_units::internals::Spawn;
use campfire_units::{
    BodyForm, BodyShape, Dead, Destination, GroundPoint, Layer, Life, MoveStep, Owner, SeenBy,
    UnitTypeCore, Units, UnitsWorld,
};
use campfire_values::{PackagePath, PathId, Rank, Scalar, ScriptSource, Team, TeamSet, UnitType};
use campfire_visibility::{OutView, SettingValue};
use campfire_vision::Vision;

use crate::{arm, combatant};

mod acquire;
mod retaliation;

const ONE: i64 = 1 << 24;
/// The MOBA 3v3's creep and tower AI as they were when these tests were written: the
/// engine's tests keep their own copies, so a change to the MOBA's mode changes none of them.
/// Their matches declare no vision, where every team sees every unit, and bind none of its API:
/// `nearest` takes the place of `ctx.nearest_visible`, the nearest of the units `ctx.find`
/// finds, and no test asks `can_see`.
const CREEP_AI: &str = r#"
fn on_think(ctx, unit) {
    let target = defend_hero(ctx, unit);
    if target == () {
        target = keep_target(unit);
    }
    if target == () {
        target = nearest(ctx, unit, unit.params.aggro_range, "enemies:creep");
    }
    if target == () {
        target = nearest(ctx, unit, unit.params.aggro_range, "enemies:avatar");
    }
    if target == () {
        target = nearest(ctx, unit, unit.params.aggro_range, "enemies:structure");
    }
    if target == () {
        ctx.order_follow_path();
    } else if target != unit.attack_target {
        ctx.order_attack(target);
    }
}

fn defend_hero(ctx, unit) {
    for ally in ctx.find(unit, unit.position, unit.params.help_range, "allies:avatar") {
        for attacker in ally.recent_attackers(unit.params.help_window_ms) {
            if attacker.is_avatar && attacker.is_enemy_of(unit) && in_reach(unit, attacker) {
                return attacker;
            }
        }
    }
    ()
}

fn keep_target(unit) {
    let target = unit.attack_target;
    if target != () && target.is_alive && in_reach(unit, target) {
        target
    } else {
        ()
    }
}

fn in_reach(unit, other) {
    unit.position.is_within(other.position, unit.params.aggro_range)
}
"#;
const TOWER_AI: &str = r#"
fn on_think(ctx, tower) {
    let range = tower.attack_range;
    let target = defend_hero(ctx, tower, range);
    if target == () {
        let current = tower.attack_target;
        if current != () && current.is_alive && tower.position.is_within(current.position, range) {
            target = current;
        }
    }
    if target == () {
        target = nearest(ctx, tower, range, "enemies:creep");
    }
    if target == () {
        target = nearest(ctx, tower, range, "enemies:avatar");
    }
    if target != () && target != tower.attack_target {
        ctx.order_attack(target);
    }
}

fn defend_hero(ctx, tower, range) {
    for ally in ctx.find(tower, tower.position, range, "allies:avatar") {
        for attacker in ally.recent_attackers(tower.params.help_window_ms) {
            if attacker.is_avatar && attacker.is_enemy_of(tower) && tower.position.is_within(attacker.position, range) {
                return attacker;
            }
        }
    }
    ()
}
"#;

/// `nearest` of `CREEP_AI` and `TOWER_AI`: the unit `ctx.find` finds within `range` of `unit`
/// that `filter` selects, nearest it, the first by stable id of those as near.
const NEAREST: &str = "
fn nearest(ctx, unit, range, filter) {
    let nearest = ();
    for other in ctx.find(unit, unit.position, range, filter) {
        if nearest == () || unit.position.distance_to(other.position) < unit.position.distance_to(nearest.position) {
            nearest = other;
        }
    }
    nearest
}
";

/// The script of `source`, an AI that calls `nearest`, with it.
fn ai(source: &str) -> String {
    format!("{source}{NEAREST}")
}

const CAMP_AI: &str = "
fn on_think(ctx, unit) {
    let away = unit.position.distance_to(unit.spawn_position);
    if away > unit.params.leash_range {
        ctx.order_reset();
        return;
    }
    let target = unit.attack_target;
    if target != () && target.is_alive {
        return;
    }
    for attacker in unit.recent_attackers(unit.params.aggro_window_ms) {
        ctx.order_attack(attacker);
        return;
    }
    if away > unit.params.home_slack {
        ctx.order_move(unit.spawn_position);
    }
}
";

const fn raw(x: i64, y: i64, z: i64) -> Vec3 {
    Vec3::new(Num::from_bits(x), Num::from_bits(y), Num::from_bits(z))
}

/// 100 health, and 30 damage within 2 m, 2 ticks after the start of an attack every 5 ticks.
fn fighter_stats() -> Armed {
    combatant(100, 2, 2, 5, 30).on_death(OnDeath::Stay)
}

/// A still target that never attacks and despawns when it dies.
pub(super) const fn still_target(health: i64) -> Armed {
    Armed::unarmed(Num::from_bits(health << 24))
}

pub(super) const fn meter() -> MoveStep {
    MoveStep::new(Num::ONE).unwrap()
}

pub(super) fn orders_match() -> Match {
    orders_match_with_paths(Paths::default())
}

fn orders_match_with_paths(paths: Paths) -> Match {
    let limits = ScriptLimits::ROOMY;
    orders_match_with(paths, limits)
}

/// The capabilities of an orders match.
pub(super) const ORDERS: [Capability; 4] = [
    Capability::Stats,
    Capability::Combat,
    Capability::Navigation,
    Capability::Orders,
];

/// A match of `ORDERS` with `paths`, whose scripts run within `limits`, and the stat book a
/// weapon reads.
fn orders_match_with(paths: Paths, limits: ScriptLimits) -> Match {
    let mut game = Match::builder(&ORDERS).players(2).limits(limits).build();
    Navigation::load_paths(&mut game, paths);
    Combat::load_weapon_stats(&mut game);
    game
}

/// The next type of the mode, armed as `armed`, walking `step` a tick when given.
pub(super) fn armed(game: &mut Match, armed: Armed, step: Option<MoveStep>) -> UnitType {
    let unit_type = armed.load(game);
    if let Some(step) = step {
        Units::give_type(game, unit_type, step);
    }
    unit_type
}

/// A spawn group of a walker of its own, which shares a route with none.
fn lone() -> StableId {
    IdAllocator::default().allocate()
}

fn move_to(id: StableId, x: i64, z: i64) -> Vec<u8> {
    Order::payload(&[Order::one(
        id,
        OrdersDirective::Move {
            to: GroundPoint {
                x: Num::int(x),
                z: Num::int(z),
            },
        },
    )])
}

fn attack(id: StableId, target: StableId) -> Vec<u8> {
    Order::payload(&[Order::one(id, OrdersDirective::Attack { target })])
}

/// The heroes of slots 0 and 1, a meter a tick: slot 0 at the origin, slot 1 at x = 4 and y = 2.
#[derive(Debug, Clone, Copy)]
struct TwoHeroes {
    first: StableId,
    second: StableId,
}

impl TwoHeroes {
    /// Spawns the heroes into `game`, an orders match.
    fn place(game: &mut Match) -> Self {
        let hero = armed(game, fighter_stats(), Some(meter()));
        Self {
            first: Spawn::of(hero, (0, 0, 0))
                .team(Team::new(0))
                .owner(PlayerSlot::new(0))
                .place(game),
            second: Spawn::of(hero, (4, 2, 0))
                .team(Team::new(0))
                .owner(PlayerSlot::new(1))
                .place(game),
        }
    }
}

#[test]
fn a_hero_walks_to_its_players_target() {
    let mut game = orders_match();
    let TwoHeroes { first, second } = TwoHeroes::place(&mut game);
    game.step_with(&[(PlayerSlot::new(0), &move_to(first, 0, 5))]);
    // Straight along z, one meter a tick: exact, and done in the fifth tick.
    assert_eq!(game.part::<Position>(first).get(), Vec3::from((0, 0, 1)));
    assert_eq!(
        game.part::<Destination>(first).get(),
        Some(Vec3::from((0, 0, 5)))
    );
    assert_eq!(game.part::<Position>(second).get(), Vec3::from((4, 2, 0)));
    assert_eq!(game.part::<Destination>(second).get(), None);
    game.run_until(5);
    assert_eq!(game.part::<Position>(first).get(), Vec3::from((0, 0, 5)));
    assert_eq!(game.part::<Destination>(first).get(), None);

    // Offset (3, 0, 4) from slot 1's hero, distance 5: the first meter is 3/5 and 4/5, each
    // rounded once: 10 066 329.6 → 10 066 330 and 13 421 772.8 → 13 421 773. The order keeps
    // the hero's height, y = 2.
    game.step_with(&[(PlayerSlot::new(1), &move_to(second, 7, 4))]);
    assert_eq!(
        game.part::<Position>(second).get(),
        raw(4 * ONE + 10_066_330, 2 * ONE, 13_421_773)
    );
    assert_eq!(
        game.part::<Destination>(second).get(),
        Some(Vec3::from((7, 2, 4)))
    );
}

/// The heroes of `TwoHeroes`, placed into `game`, the first with its weapon in slot 0 and a train
/// in slot 1.
fn trainer(game: &mut Match) -> TwoHeroes {
    let heroes = TwoHeroes::place(game);
    let train = Production::add_train(game, UnitType::new(0), Ticks::ZERO, None);
    let entity = game.unit_entity(heroes.first);
    let mut unit = game.entity_mut(entity);
    let mut held = unit.get_components_mut::<SlotsMut>().unwrap();
    held.grant(SlotKind::new(0), &[train], Some(Rank::FIRST));
    heroes
}

#[test]
fn a_slot_order_of_an_action_whose_when_its_unit_fails_is_refused() {
    // The train in slot 1 needs an avatar, and the hero, of a type of no tags, is none.
    let mut game = orders_match();
    let TwoHeroes { first: hero, .. } = trainer(&mut game);
    let train = game
        .part::<ActionSlots>(hero)
        .slot(1)
        .unwrap()
        .action
        .unwrap();
    let unmet = Filter::of_match(&game, "all:avatar");
    ActionBook::amend(&mut game, |_, book| book.set_when(train, Some(unmet)));
    game.step_orders(
        PlayerSlot::new(0),
        &[Order::one(
            hero,
            OrdersDirective::Slot {
                slot: 1,
                target: ActionTarget::None,
            },
        )],
    );
    let progress = game.part::<ActionProgress>(hero);
    assert_eq!(progress.in_progress(), None);
    assert_eq!(dropped(&game), [(Some(hero), OrderDropCause::Unusable)]);
}

#[test]
fn a_slot_order_starts_a_cast_or_a_train_and_no_other_kind() {
    let mut game = orders_match();
    let TwoHeroes {
        first: hero,
        second: other,
    } = trainer(&mut game);
    let ordered = |game: &Match| game.part::<ActionProgress>(hero).in_progress();
    let slot = |slot| {
        Order::payload(&[Order::one(
            hero,
            OrdersDirective::Slot {
                slot,
                target: ActionTarget::None,
            },
        )])
    };
    // The weapon's slot, a slot it does not have and a train it has not learned, in slot 2,
    // order nothing; the train's orders a train, which no capability here starts.
    let train = game
        .part::<ActionSlots>(hero)
        .slot(1)
        .unwrap()
        .action
        .unwrap();
    let entity = game.unit_entity(hero);
    let mut unit = game.entity_mut(entity);
    let mut held = unit.get_components_mut::<SlotsMut>().unwrap();
    held.grant(SlotKind::new(0), &[train], None);
    let train_order = InProgress::Order {
        aim: SlotAim {
            slot: 1,
            target: ActionTarget::None,
        },
        phase: OrderPhase::Ordered,
    };
    for (at, order) in [(0, None), (7, None), (2, None), (1, Some(train_order))] {
        game.step_with(&[(PlayerSlot::new(0), &slot(at))]);
        assert_eq!(ordered(&game), order, "slot {at}");
        let kind = [(Some(hero), OrderDropCause::SlotKind)];
        assert_eq!(
            dropped(&game),
            if order.is_some() { &[][..] } else { &kind },
            "slot {at}"
        );
    }

    // With a vision grid, the train at a unit: at the other hero while no team sees it, nothing
    // changes; at the hero itself, of its own team with no `SeenBy`, and at the other once team 0
    // sees it, the order takes its target.
    Vision::fog_grid(&mut game, 1);
    game.insert_parts(other, SeenBy::new(TeamSet::NONE));
    let at_unit = |unit| {
        Order::payload(&[Order::one(
            hero,
            OrdersDirective::Slot {
                slot: 1,
                target: ActionTarget::Unit(unit),
            },
        )])
    };
    let aimed = |unit| InProgress::Order {
        aim: SlotAim {
            slot: 1,
            target: ActionTarget::Unit(unit),
        },
        phase: OrderPhase::Ordered,
    };
    game.step_with(&[(PlayerSlot::new(0), &at_unit(other))]);
    assert_eq!(ordered(&game), Some(train_order));
    assert_eq!(dropped(&game), [(Some(hero), OrderDropCause::Hidden)]);
    // A player's entity of the hero's team holds a team and no `SeenBy`, and is no unit: an order
    // at it changes nothing either.
    let own = PlayerSlot::new(0);
    Players::spawn(&mut game, 1, 0);
    game.step_with(&[(PlayerSlot::new(0), &at_unit(StableId::of_player(own)))]);
    assert_eq!(ordered(&game), Some(train_order));
    game.step_with(&[(PlayerSlot::new(0), &at_unit(hero))]);
    assert_eq!(ordered(&game), Some(aimed(hero)));
    game.insert_parts(other, SeenBy::new(TeamSet::of(Team::new(0))));
    game.step_with(&[(PlayerSlot::new(0), &at_unit(other))]);
    assert_eq!(ordered(&game), Some(aimed(other)));

    // A predicting client holds only what its team sees, and takes each unit it holds as seen:
    // the train at the other hero, which no team's vision sees and which the client holds as the
    // server sent it, takes its target, where the server above dropped it.
    let mut client = Match::builder(&ORDERS).role(Role::Client).build();
    Combat::load_weapon_stats(&mut client);
    let TwoHeroes { second: held, .. } = trainer(&mut client);
    assert_eq!(held, other);
    Vision::fog_grid(&mut client, 1);
    client.insert_parts(held, (SeenBy::new(TeamSet::NONE), Unpredicted));
    client.step_with(&[(PlayerSlot::new(0), &at_unit(held))]);
    assert_eq!(ordered(&client), Some(aimed(held)));
}

#[test]
fn only_its_players_orders_in_the_orders_capability_move_a_unit() {
    let mut game = orders_match();
    let TwoHeroes { first, second } = TwoHeroes::place(&mut game);
    game.step_with(&[
        (PlayerSlot::new(0), &move_to(first, 0, 5)),
        (PlayerSlot::new(0), &move_to(first, 0, -5)),
    ]);
    // The last order in a tick wins.
    assert_eq!(game.part::<Position>(first).get(), Vec3::from((0, 0, -1)));
    assert_eq!(
        game.part::<Destination>(first).get(),
        Some(Vec3::from((0, 0, -5)))
    );

    // Past the world's bound, which bounds a match without a map: it clamps to the edge.
    let beyond = Order::payload(&[Order::one(
        first,
        OrdersDirective::Move {
            to: GroundPoint {
                x: Vec3::BOUND + Num::EPSILON,
                z: -Num::int(1),
            },
        },
    )]);
    let edge = Order::payload(&[Order::one(
        second,
        OrdersDirective::Move {
            to: GroundPoint {
                x: Vec3::BOUND,
                z: Num::ZERO,
            },
        },
    )]);
    let not_an_order = Command::encode(&[Command {
        to: Addressee::Capability(Capability::Orders),
        body: b"not an order",
    }]);
    // A valid order, sent to a capability the mode did not declare.
    let order = Order::one(
        first,
        OrdersDirective::Move {
            to: GroundPoint {
                x: Num::int(9),
                z: Num::int(9),
            },
        },
    )
    .encode();
    let undeclared = Command::encode(&[Command {
        to: Addressee::Capability(Capability::Items),
        body: &order,
    }]);
    let unread = game.step_with_unread(&[
        (PlayerSlot::new(0), &beyond),
        (PlayerSlot::new(0), &not_an_order),
        (PlayerSlot::new(0), &undeclared),
        (PlayerSlot::new(0), &order),
        (PlayerSlot::new(0), &move_to(second, 9, 9)),
        (PlayerSlot::new(2), &move_to(first, 9, 9)),
        (PlayerSlot::new(1), &edge),
    ]);
    // Nothing reads three of player 0's: the order's body sent as a payload, which is no list of
    // commands, first, then, in their order, the body the orders do not decode and the order to
    // items, which the match does not install (02-engine-core.md, A command nothing reads is
    // counted).
    let unread_of = |cause| UnreadCommand {
        player_slot: PlayerSlot::new(0),
        cause,
    };
    assert_eq!(
        unread,
        [
            unread_of(UnreadCause::Flawed),
            unread_of(UnreadCause::Undecodable(Addressee::Capability(
                Capability::Orders
            ))),
            unread_of(UnreadCause::Unaddressed(Addressee::Capability(
                Capability::Items
            ))),
        ]
    );
    // Only the order past the bound reaches the first hero, which walks 1 m along z = −1 towards
    // the edge; the second takes only its own player's.
    assert_eq!(game.part::<Position>(first).get(), Vec3::from((1, 0, -1)));
    assert_eq!(
        game.part::<Destination>(first).get(),
        Some(Vec3::new(Vec3::BOUND, Num::ZERO, -Num::int(1)))
    );
    assert_eq!(
        game.part::<Destination>(second).get(),
        Some(Vec3::new(Vec3::BOUND, Num::int(2), Num::ZERO))
    );

    // Player 0 out of play: its order applies while it sees what its team sees, the default, and
    // none does once it sees what a spectator sees; player 1's applies either way.
    assert_eq!(
        game.resource::<MatchFacts>().visibility.out(),
        OutView::Team
    );
    Players::spawn(&mut game, 2, 0);
    let out = game.player_entity(PlayerSlot::new(0)).unwrap();
    game.entity_mut(out).insert(OutOfPlay);
    let destination = |game: &Match, unit| game.part::<Destination>(unit).get();
    for (view, x) in [(OutView::Team, 3_i16), (OutView::Spectators, 6)] {
        game.resource_mut::<MatchFacts>()
            .visibility
            .set(SettingValue::Out(view))
            .unwrap();
        let before = destination(&game, first);
        game.step_with(&[
            (PlayerSlot::new(0), &move_to(first, x.into(), 3)),
            (PlayerSlot::new(1), &move_to(second, x.into(), 3)),
        ]);
        let ordered = Some(Vec3::from((x, 0, 3)));
        let first_to = if view == OutView::Team {
            ordered
        } else {
            before
        };
        assert_eq!(destination(&game, first), first_to, "{view:?}");
        assert_eq!(
            destination(&game, second),
            Some(Vec3::from((x, 2, 3))),
            "{view:?}"
        );
    }
}

#[test]
fn an_attack_chases_winds_up_and_strikes_each_period() {
    let mut game = orders_match();
    let hero = armed(&mut game, fighter_stats(), Some(meter()));
    let dummy = armed(&mut game, still_target(100), None);
    let fighter = Spawn::of(hero, (0, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    let dummy = Spawn::of(dummy, (6, 0, 0))
        .team(Team::new(1))
        .place(&mut game);

    // Ticks 0 to 3 walk 4 m, to 2 m from the dummy. Tick 4 starts an attack: it strikes in tick
    // 6, and the next may start in tick 4 + 5 = 9.
    game.step_with(&[(PlayerSlot::new(0), &attack(fighter, dummy))]);
    game.run_until(4);
    assert_eq!(game.part::<Position>(fighter).get(), Vec3::from((4, 0, 0)));
    assert_eq!(Orders::strikes_at(&game, fighter), None);
    game.run_until(6);
    assert_eq!(Orders::strikes_at(&game, fighter), Some(Tick::new(6)));
    assert_eq!(Stats::health(&game, dummy), 100);
    game.run_until(7);
    assert_eq!(Stats::health(&game, dummy), 70);
    assert_eq!(Orders::ready_at(&game, fighter), Tick::new(9));
    assert_eq!(game.part::<Destination>(fighter).get(), None);

    // Strikes in ticks 11, 16 and 21 take 70 to 40, 10 and 0: the dummy dies in tick 21.
    game.run_until(21);
    assert_eq!(Stats::health(&game, dummy), 10);
    game.run_until(22);
    assert!(game.try_part::<Dead>(dummy).is_some());
    // The next tick finds the target dead, drops it, and stays.
    game.run_until(23);
    assert_eq!(game.part::<ActionProgress>(fighter).attack_target(), None);
    assert_eq!(game.part::<Position>(fighter).get(), Vec3::from((4, 0, 0)));
}

#[test]
fn a_move_cancels_a_windup_but_not_a_back_swing() {
    let mut game = orders_match();
    let hero = armed(&mut game, fighter_stats(), Some(meter()));
    let dummy = armed(&mut game, still_target(100), None);
    let fighter = Spawn::of(hero, (0, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    let dummy = Spawn::of(dummy, (2, 0, 0))
        .team(Team::new(1))
        .place(&mut game);

    // An attack starts in tick 0, in range; a move in tick 1 cancels it before its strike in
    // tick 2, and leaves the fighter ready: the attack ordered in tick 2 starts at once.
    game.step_with(&[(PlayerSlot::new(0), &attack(fighter, dummy))]);
    assert_eq!(Orders::strikes_at(&game, fighter), Some(Tick::new(2)));
    game.step_with(&[(PlayerSlot::new(0), &move_to(fighter, 0, 0))]);
    assert_eq!(game.part::<ActionProgress>(fighter).attack_target(), None);
    assert_eq!(Orders::strikes_at(&game, fighter), None);
    assert_eq!(Orders::ready_at(&game, fighter), Tick::new(0));
    game.step_with(&[(PlayerSlot::new(0), &attack(fighter, dummy))]);
    assert_eq!(Stats::health(&game, dummy), 100);
    assert_eq!(Orders::strikes_at(&game, fighter), Some(Tick::new(4)));
    game.run_until(5);
    assert_eq!(Stats::health(&game, dummy), 70);
    assert_eq!(Orders::ready_at(&game, fighter), Tick::new(7));

    // A move in tick 5, after the strike, costs nothing: back to the dummy in tick 6, 2 m
    // away, the next attack starts in tick 7, when ready, and strikes in tick 9.
    game.step_with(&[(PlayerSlot::new(0), &move_to(fighter, -1, 0))]);
    assert_eq!(game.part::<Position>(fighter).get(), Vec3::from((-1, 0, 0)));
    game.step_with(&[(PlayerSlot::new(0), &attack(fighter, dummy))]);
    assert_eq!(game.part::<Position>(fighter).get(), Vec3::from((0, 0, 0)));
    game.run_until(9);
    assert_eq!(Orders::strikes_at(&game, fighter), Some(Tick::new(9)));
    assert_eq!(Stats::health(&game, dummy), 70);
    game.run_until(10);
    assert_eq!(Stats::health(&game, dummy), 40);
}

#[test]
fn attack_orders_need_a_living_enemy() {
    let mut game = orders_match();
    let hero = armed(&mut game, fighter_stats(), Some(meter()));
    let [weak, strong] = [30, 100].map(|health| armed(&mut game, still_target(health), None));
    let fighter = Spawn::of(hero, (0, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    let ally = Spawn::of(hero, (1, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(1))
        .place(&mut game);
    let gone = Spawn::of(weak, (9, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    let enemy = Spawn::of(strong, (1, 0, 0))
        .team(Team::new(1))
        .place(&mut game);

    // The fighter kills `gone` in tick 9: it reaches 7 m in tick 6, 2 m from it, starts an
    // attack in tick 7 and strikes 2 ticks later.
    game.step_with(&[(PlayerSlot::new(0), &attack(fighter, gone))]);
    game.run_until(9);
    assert_eq!(Stats::health(&game, gone), 30);
    game.run_until(10);
    assert!(game.try_part::<Dead>(gone).is_some());

    for order in [
        attack(fighter, ally),
        attack(fighter, fighter),
        attack(fighter, gone),
    ] {
        game.step_with(&[(PlayerSlot::new(0), &order)]);
        assert_eq!(
            game.part::<ActionProgress>(fighter).attack_target(),
            None,
            "{order:?}"
        );
        assert_eq!(
            dropped(&game),
            [(Some(fighter), OrderDropCause::NoWeapon)],
            "{order:?}"
        );
    }

    // With a vision grid, an attack aims only at a unit the fighter's team sees as the order
    // applies. The enemy has no `SeenBy`, as a unit spawned after the last Vision stage, so its
    // own team alone sees it; then team 1 alone sees it; then team 0 does too.
    Vision::fog_grid(&mut game, 2);
    let enemies = TeamSet::of(Team::new(1));
    for seers in [None, Some(enemies), Some(enemies.with(Team::new(0)))] {
        if let Some(seers) = seers {
            game.insert_parts(enemy, SeenBy::new(seers));
        }
        game.step_with(&[(PlayerSlot::new(0), &attack(fighter, enemy))]);
        let expected = seers.is_some_and(|seers| seers.contains(Team::new(0)));
        assert_eq!(
            game.part::<ActionProgress>(fighter).attack_target(),
            expected.then_some(enemy),
            "{seers:?}"
        );
        let hidden = [(Some(fighter), OrderDropCause::Hidden)];
        assert_eq!(
            dropped(&game),
            if expected { &[][..] } else { &hidden },
            "{seers:?}"
        );
    }

    // An attack of the fighter and an unarmed hero of its player: the fighter takes it, so the
    // unarmed hero's drop leaves the order taken.
    let unarmed = Spawn::of(strong, (0, 0, 2))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    game.step_with(&[(
        PlayerSlot::new(0),
        &order_to(
            &[fighter, unarmed],
            OrdersDirective::Attack { target: enemy },
        ),
    )]);
    assert_eq!(
        game.part::<ActionProgress>(fighter).attack_target(),
        Some(enemy)
    );
    let drops: Vec<_> = game
        .resource::<DroppedOrders<OrderDropCause>>()
        .iter()
        .copied()
        .collect();
    assert_eq!(
        drops,
        [DroppedOrder {
            player_slot: PlayerSlot::new(0),
            number: 0,
            unit: Some(unarmed),
            cause: OrderDropCause::NoWeapon,
            untaken: false,
        }]
    );
    assert_eq!(
        game.resource::<DroppedOrders<OrderDropCause>>()
            .untaken()
            .count(),
        0
    );

    // A move of both: the fighter walks, and the unarmed hero, of a type with no step, drops it
    // as no walker, which leaves the order taken; its own move no one takes.
    let to = GroundPoint {
        x: Num::int(-5),
        z: Num::ZERO,
    };
    let walk = order_to(&[fighter, unarmed], OrdersDirective::Move { to });
    game.step_with(&[(PlayerSlot::new(0), &walk)]);
    let destination = game.part::<Destination>(fighter).get();
    assert_eq!(destination, Some(Vec3::from((-5, 0, 0))));
    let dropped_orders = game.resource::<DroppedOrders<OrderDropCause>>();
    let drops: Vec<_> = dropped_orders.iter().copied().collect();
    assert_eq!(
        drops,
        [DroppedOrder {
            player_slot: PlayerSlot::new(0),
            number: 0,
            unit: Some(unarmed),
            cause: OrderDropCause::NoWalker,
            untaken: false,
        }]
    );
    game.step_with(&[(PlayerSlot::new(0), &move_to(unarmed, 5, 5))]);
    assert_eq!(dropped(&game), [(Some(unarmed), OrderDropCause::NoWalker)]);

    // A dead hero takes no order, and no one can order an attack on it. The fighter, 1 m away,
    // starts in tick 0 and kills it in tick 2.
    let mut game = orders_match();
    let hero = armed(&mut game, fighter_stats(), Some(meter()));
    let weak = armed(
        &mut game,
        combatant(10, 0, 0, 1, 0).on_death(OnDeath::Stay),
        Some(meter()),
    );
    let fighter = Spawn::of(hero, (0, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    let doomed = Spawn::of(weak, (1, 0, 0))
        .team(Team::new(1))
        .owner(PlayerSlot::new(1))
        .place(&mut game);
    game.step_with(&[(PlayerSlot::new(0), &attack(fighter, doomed))]);
    game.run_until(3);
    assert!(game.try_part::<Dead>(doomed).is_some());
    game.step_with(&[
        (PlayerSlot::new(1), &move_to(doomed, 5, 5)),
        (PlayerSlot::new(0), &attack(fighter, doomed)),
    ]);
    assert_eq!(game.part::<Position>(doomed).get(), Vec3::from((1, 0, 0)));
    assert_eq!(game.part::<ActionProgress>(fighter).attack_target(), None);
    // The dead hero's move has no unit to carry it; the attack on it, no weapon to.
    assert_eq!(
        dropped(&game),
        [
            (None, OrderDropCause::NoUnit),
            (Some(fighter), OrderDropCause::NoWeapon)
        ]
    );
    let orders: Vec<_> = game
        .resource::<DroppedOrders<OrderDropCause>>()
        .untaken()
        .map(|drop| (drop.player_slot, drop.number))
        .collect();
    assert_eq!(orders, [(PlayerSlot::new(1), 0), (PlayerSlot::new(0), 0)]);
}

/// The orders the last tick dropped, each a single unit's whole order: each one's unit and its
/// cause.
fn dropped(game: &Match) -> Vec<(Option<StableId>, OrderDropCause)> {
    let dropped = game.resource::<DroppedOrders<OrderDropCause>>();
    assert_eq!(
        dropped.tick().get() + 1,
        game.resource::<SimTick>().start().get()
    );
    assert!(dropped.iter().all(|drop| drop.untaken));
    assert_eq!(dropped.untaken().count(), dropped.iter().count());
    dropped.iter().map(|drop| (drop.unit, drop.cause)).collect()
}

/// 1000 health; reaches nothing and never moves, so only its target changes.
fn standing() -> Armed {
    combatant(1000, 0, 0, 1, 0).on_death(OnDeath::Stay)
}

const fn meters(value: i64) -> Scalar {
    Scalar::Decimal(Num::int(value))
}

#[test]
fn a_tower_prefers_creeps_and_defends_its_heroes() {
    let mut game = orders_match();
    let hero = Orders::ai_type(&mut game, &["avatar"], &[], None);
    let creep = Orders::ai_type(&mut game, &["creep"], &[], None);
    let window = ("help_window_ms", Scalar::Int(2000));
    let tower_type = Orders::ai_type(
        &mut game,
        &["structure", "tower"],
        &[window],
        Some(&ai(TOWER_AI)),
    );
    // The tower strikes 10 within 5 m, a tick into an attack every 3 ticks. The enemy hero
    // strikes the ally hero, 2 m away, a tick into its attack.
    let foe_hero = Orders::ai_type(&mut game, &["avatar"], &[], None);
    let tower_type = arm(
        &mut game,
        tower_type,
        combatant(1000, 5, 1, 3, 10).on_death(OnDeath::Stay),
    );
    let hero = arm(&mut game, hero, standing());
    let foe_hero = arm(
        &mut game,
        foe_hero,
        combatant(1000, 3, 1, 30, 5).on_death(OnDeath::Stay),
    );
    let creep = arm(&mut game, creep, standing());
    let tower = Spawn::of(tower_type, (0, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    let ally = Spawn::of(hero, (1, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    let owner = Owner::new(PlayerSlot::new(0));
    let foe = Spawn::of(foe_hero, (3, 0, 0)).parts(owner).place(&mut game);
    let enemy_creep = Spawn::of(creep, (4, 0, 0)).place(&mut game);
    assert_eq!(tower.get(), 0);

    // The tower thinks every 8 ticks, 250 ms at 30 ticks a second being 7.5, in the ticks that
    // leave its id 0: ticks 0 and 8. In tick 0 no ally was struck: it takes the creep 4 m away
    // over the hero 3 m away. The enemy hero strikes the ally in tick 2, so in tick 8 the tower
    // defends it.
    let mut targets = Vec::new();
    for tick in 0..=9 {
        match tick {
            1 => game.step_with(&[(PlayerSlot::new(0), &attack(foe, ally))]),
            _ => game.step_with(&[]),
        }
        targets.push(game.part::<ActionProgress>(tower).attack_target());
    }
    let expected = [vec![Some(enemy_creep); 8], vec![Some(foe); 2]].concat();
    assert_eq!(targets, expected);
    // Its attacks on the creep start in ticks 0, 3 and 6 and strike a tick later; the next is
    // ready in tick 9, on the hero, and strikes in tick 10.
    assert_eq!(Stats::health(&game, enemy_creep), 970);
    assert_eq!(Stats::health(&game, foe), 1000);
    game.step_with(&[]);
    assert_eq!(Stats::health(&game, foe), 990);
}

#[test]
fn a_creep_takes_an_enemy_structure_last_and_keeps_it() {
    let mut game = orders_match();
    let params = [
        ("aggro_range", meters(7)),
        ("help_range", meters(5)),
        ("help_window_ms", Scalar::Int(2000)),
    ];
    Orders::ai_type(&mut game, &["avatar"], &[], None);
    let structure = Orders::ai_type(&mut game, &["structure"], &[], None);
    let creep = Orders::ai_type(&mut game, &["creep"], &params, Some(&ai(CREEP_AI)));
    let still_creep = Orders::ai_type(&mut game, &["creep"], &[], None);
    for unit_type in [structure, creep, still_creep] {
        arm(&mut game, unit_type, standing());
    }
    let unit = |game: &mut Match, unit_type, team, at| {
        Spawn::of(unit_type, at).team(Team::new(team)).place(game)
    };
    let first = unit(&mut game, creep, 0, Vec3::from((0, 0, 0)));
    let second = unit(&mut game, creep, 0, Vec3::from((0, 0, 20)));
    let tower = unit(&mut game, structure, 1, Vec3::from((5, 0, 0)));
    let wall = unit(&mut game, structure, 1, Vec3::from((0, 0, 24)));
    let rival = unit(&mut game, still_creep, 1, Vec3::from((0, 0, 26)));
    assert_eq!([first, second].map(StableId::get), [0, 1]);

    // The first creep thinks in tick 0: only the tower is in its 7 m, so it takes it. The second
    // thinks in tick 1: the rival creep 6 m away goes before the wall 4 m away.
    game.step_with(&[]);
    assert_eq!(
        game.part::<ActionProgress>(first).attack_target(),
        Some(tower)
    );
    game.step_with(&[]);
    assert_eq!(
        game.part::<ActionProgress>(second).attack_target(),
        Some(rival)
    );
    assert_eq!(game.part::<ActionProgress>(wall).attack_target(), None);

    // A rival creep 3 m from the first creep comes; at its think in tick 8, it keeps the tower.
    unit(&mut game, still_creep, 1, Vec3::from((3, 0, 0)));
    game.run_until(8);
    game.step_with(&[]);
    assert_eq!(
        game.part::<ActionProgress>(first).attack_target(),
        Some(tower)
    );
}

#[test]
fn creeps_think_in_turn_and_take_the_targets_their_script_picks() {
    let mut game = orders_match();
    let hero = Orders::ai_type(&mut game, &["avatar"], &[], None);
    Orders::ai_type(&mut game, &["structure"], &[], None);
    let still_creep = Orders::ai_type(&mut game, &["creep"], &[], None);
    let params = [
        ("aggro_range", meters(7)),
        ("help_range", meters(5)),
        ("help_window_ms", Scalar::Int(2000)),
    ];
    let creep = Orders::ai_type(&mut game, &["creep"], &params, Some(&ai(CREEP_AI)));
    for unit_type in [still_creep, creep] {
        arm(&mut game, unit_type, standing());
    }
    // The foe strikes within 4 m, a tick into its attack.
    let hero = arm(
        &mut game,
        hero,
        combatant(1000, 4, 1, 30, 5).on_death(OnDeath::Stay),
    );
    let unit = |game: &mut Match, unit_type, team, at| {
        Spawn::of(unit_type, at).team(Team::new(team)).place(game)
    };
    let owner = Owner::new(PlayerSlot::new(0));
    let foe = Spawn::of(hero, (3, 0, 0))
        .team(Team::new(1))
        .parts(owner)
        .place(&mut game);
    let first = unit(&mut game, creep, 0, Vec3::from((0, 0, 0)));
    let second = unit(&mut game, creep, 0, Vec3::from((0, 0, 2)));
    let rival = unit(&mut game, still_creep, 1, Vec3::from((6, 0, 0)));
    let ally = unit(&mut game, hero, 0, Vec3::from((0, 0, -1)));
    // Far from everything, with a target it cannot reach.
    let lone = unit(&mut game, creep, 0, Vec3::from((0, 0, 50)));
    ProgressDues::change_unit(&mut game, lone, |progress, dues| {
        progress.set_attack_target(Some(AttackTarget::ordered(rival)), dues);
    });
    assert_eq!([first, second, lone].map(StableId::get), [1, 2, 5]);

    // Every 8 ticks, in the ticks that leave their ids: the first creep in ticks 1 and 9, the
    // second in 2 and 10, the lone one in 5. At first each takes the rival creep, 6 m and
    // √40 ≈ 6.32 m away, over the foe, 3 m and √13 ≈ 3.61 m away. The foe strikes their ally in
    // tick 4, so each defends it at its next think. The lone creep's target is beyond its 7 m:
    // with nothing in reach, it goes back to its path.
    let mut targets = Vec::new();
    for tick in 0..=10 {
        match tick {
            3 => game.step_with(&[(PlayerSlot::new(0), &attack(foe, ally))]),
            _ => game.step_with(&[]),
        }
        targets.push(
            [first, second, lone].map(|unit| game.part::<ActionProgress>(unit).attack_target()),
        );
    }
    let expected: Vec<_> = (0..=10)
        .map(|tick| {
            let first = match tick {
                0 => None,
                1..=8 => Some(rival),
                _ => Some(foe),
            };
            let second = match tick {
                0 | 1 => None,
                2..=9 => Some(rival),
                _ => Some(foe),
            };
            let lone = (tick < 5).then_some(rival);
            [first, second, lone]
        })
        .collect();
    assert_eq!(targets, expected);
}

/// A unit's AI waits while it is dead, and thinks again once it respawns, as `NextThink`'s
/// revival pushes it (04-capabilities/00-overview.md, One due index for each timed process).
#[test]
fn a_units_ai_waits_while_it_is_dead_and_thinks_again_once_it_respawns() {
    let mut game = orders_match();
    let striker = Orders::ai_type(
        &mut game,
        &[],
        &[],
        Some(
            r#"fn on_think(ctx, unit) { ctx.order_attack(ctx.find(unit, unit.position, 20, "enemies")[0]); }"#,
        ),
    );
    let striker = arm(&mut game, striker, standing());
    let still = armed(&mut game, standing(), None);
    let thinker = Spawn::of(striker, (0, 0, 0)).place(&mut game);
    let enemy = Spawn::of(still, (9, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    // It thinks in tick 0 and takes the enemy as its target.
    game.step_with(&[]);
    assert_eq!(
        game.part::<ActionProgress>(thinker).attack_target(),
        Some(enemy)
    );
    // It dies in tick 1, which ends its target, and waits dead past its next think, in tick 8.
    game.drain_life(thinker);
    for _ in 1..12 {
        game.step_with(&[]);
    }
    assert!(game.try_part::<Dead>(thinker).is_some());
    assert_eq!(game.part::<ActionProgress>(thinker).attack_target(), None);
    // Back at the start of tick 13, it thinks then, as it is past due, and takes its target again.
    let entity = Mode::entity_by_id(&game, thinker.get());
    game.entity_mut(entity)
        .insert(Respawn { at: Tick::new(13) });
    for _ in 12..14 {
        game.step_with(&[]);
    }
    assert!(game.try_part::<Dead>(thinker).is_none());
    assert_eq!(
        game.part::<ActionProgress>(thinker).attack_target(),
        Some(enemy)
    );
}

/// A thinker the scripts' view lacks, here one with no team, stays due, as one whose budget is
/// spent, and thinks once the view holds it again.
#[test]
fn a_thinker_the_view_lacks_stays_due_and_thinks_once_it_holds_it() {
    let mut game = orders_match();
    let thinks = Orders::ai_type(&mut game, &[], &[], Some("fn on_think(ctx, unit) { }"));
    let thinks = arm(&mut game, thinks, standing());
    let thinker = Spawn::of(thinks, (0, 0, 0)).place(&mut game);
    let next = |game: &Match| game.part::<NextThink>(thinker).get().map(Tick::get);
    // It thinks in tick 0, its next in tick 8. With no team from tick 1, it is due since 8
    // through tick 9; back in the view in tick 10, it thinks, its next in 10 + 8 = 18.
    game.step_with(&[]);
    assert_eq!(next(&game), Some(8));
    let entity = Mode::entity_by_id(&game, thinker.get());
    let team = game.entity_mut(entity).take::<Team>().unwrap();
    for _ in 1..10 {
        game.step_with(&[]);
    }
    assert_eq!(next(&game), Some(8));
    game.entity_mut(entity).insert(team);
    game.step_with(&[]);
    assert_eq!(next(&game), Some(18));
}

#[test]
fn an_ai_needs_think_and_orders_its_unit_but_changes_nothing() {
    let mut game = orders_match();
    let ai = AiData {
        ai: ScriptSource::Own(PackagePath::parse("scripts/ai.rhai").unwrap()),
        think_ms: 250,
    };
    for source in [
        "fn thinks(ctx, unit) { }",
        "fn on_think(ctx) { }",
        "fn think(ctx, unit) { }",
    ] {
        let unit_type = Orders::ai_type(&mut game, &[], &[], None);
        let script = Units::compile_hooked(&mut game, source).unwrap();
        let error = Orders::load_ai(&mut game, unit_type, &ai, script).unwrap_err();
        assert!(matches!(error, AiError::NoThink), "{source}: {error:?}");
    }

    let meddle = r#"fn on_think(ctx, unit) {
        for ally in ctx.find(unit, unit.position, 9, "allies") {
            if ally != unit { ctx.heal(ally, 1); }
        }
    }"#;
    let meddler = Orders::ai_type(&mut game, &[], &[], Some(meddle));
    // Every type loads before a unit spawns, as a match's types do.
    let resetter = Orders::ai_type(
        &mut game,
        &[],
        &[],
        Some("fn on_think(ctx, unit) { ctx.order_reset(); }"),
    );
    let striker = Orders::ai_type(
        &mut game,
        &[],
        &[],
        Some(
            r#"fn on_think(ctx, unit) { ctx.order_attack(ctx.find(unit, unit.position, 20, "enemies")[0]); }"#,
        ),
    );
    for unit_type in [meddler, resetter, striker] {
        arm(&mut game, unit_type, standing());
    }
    let still = armed(&mut game, standing(), None);
    // The weapons the strikers learn below, which load with the books: one aims at enemies, the
    // other at allies alone.
    let [at_enemies, at_allies] = ["enemies", "allies"].map(|aim| {
        let weapon = TestWeapon::new(
            Filter::parse(aim, &TagNames::new(Release::engine_tags())).unwrap(),
            ActionRange::meters(Num::int(20)),
            Ticks::new(2),
        );
        Combat::add_weapon(&mut game, weapon)
    });
    let thinker = Spawn::of(meddler, (0, 0, 0)).place(&mut game);
    let ally = Spawn::of(still, (1, 0, 0)).place(&mut game);
    let enemy = Spawn::of(still, (9, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    ProgressDues::change_unit(&mut game, ally, |progress, dues| {
        progress.set_attack_target(Some(AttackTarget::ordered(enemy)), dues);
    });
    assert_eq!(thinker.get(), 0);

    // It thinks in tick 0: the heal of its ally, a change, fails the call, as an AI reads, orders
    // and draws.
    game.step_with(&[]);
    let failures = game.resource_mut::<ScriptFailures>().take_calls();
    assert_eq!(failures.len(), 1);
    assert_eq!(
        (failures[0].id, failures[0].hook),
        (Some(thinker), Release::hook("on_think"))
    );
    assert_eq!(failures[0].kind, FailureKind::Api(ApiError::NotForRole));
    assert_eq!(
        game.part::<ActionProgress>(ally).attack_target(),
        Some(enemy)
    );

    // A unit the mode spawned holds the place it spawned at, so its reset starts.
    let homing = Spawn::of(resetter, (2, 0, 0)).place(&mut game);
    // It thinks first in the tick of its id, 3.
    assert_eq!(homing.get(), 3);
    game.run_until(homing.get());
    game.step_with(&[]);
    assert!(game.resource::<ScriptFailures>().get().is_empty());
    assert!(game.try_part::<Resetting>(homing).is_some());

    // An attack order needs a learned weapon whose filter selects the target. Units 4 and 5 order
    // an attack on the enemy, 9 m off, in ticks 4 and 5: the first's weapon aims at enemies, and
    // attacks; the second's aims only at allies, and its call fails.
    let mut armed = |weapon| {
        let slots = TimedSlots::new(ActionSlots::new([(weapon, SlotKind::new(0), Rank::new(1))]));
        Spawn::of(striker, (0, 0, 0)).parts(slots).place(&mut game)
    };
    let hostile = armed(at_enemies);
    let friendly = armed(at_allies);
    assert_eq!([hostile.get(), friendly.get()], [4, 5]);
    game.run_until(4);
    game.step_with(&[]);
    assert_eq!(
        game.part::<ActionProgress>(hostile).attack_target(),
        Some(enemy)
    );
    assert!(game.resource::<ScriptFailures>().get().is_empty());
    game.step_with(&[]);
    let failures = game.resource_mut::<ScriptFailures>().take_calls();
    assert_eq!(failures.len(), 1);
    assert_eq!(
        (failures[0].id, failures[0].kind),
        (
            Some(friendly),
            FailureKind::Api(OrdersRefusal::NoAttack.refused())
        )
    );
    assert_eq!(game.part::<ActionProgress>(friendly).attack_target(), None);
}

#[test]
fn a_unit_that_finds_the_think_budget_spent_goes_first_next_tick() {
    // A budget of 1500 operations: a spinning call runs its 1000 and fails, which leaves 500; the
    // next is ended past those 500, so its unit stays due.
    let limits = ScriptLimits::new(ScriptLimitsData {
        per_call: NonZeroU64::new(1000).unwrap(),
        player: 1000,
        think: 1500,
        mode: 100_000,
    })
    .unwrap();
    let mut game = orders_match_with(Paths::default(), limits);
    let spinner = Orders::ai_type(&mut game, &[], &[], None);
    // 1 ms is 0.03 ticks, up to 1: both think in every tick.
    let ai = AiData {
        ai: ScriptSource::Own(PackagePath::parse("scripts/ai.rhai").unwrap()),
        think_ms: 1,
    };
    let spin = "fn on_think(ctx, unit) { loop {} }";
    let spin = Units::compile_hooked(&mut game, spin).unwrap();
    Orders::load_ai(&mut game, spinner, &ai, spin).unwrap();
    arm(&mut game, spinner, standing());
    let first = Spawn::of(spinner, (0, 0, 0)).place(&mut game);
    let second = Spawn::of(spinner, (1, 0, 0)).place(&mut game);

    // Tick 0: both due since 0; the first runs, the second finds the budget spent and stays due
    // since 0. Tick 1: the second, due since 0, goes before the first, due since 1, and the
    // first stays due. Tick 2: the first again. Each tick one call fails at its limit, and the
    // other waits; none is lost.
    let next = |game: &Match, id| {
        game.try_part::<NextThink>(id)
            .and_then(|next| next.get())
            .map(Tick::get)
    };
    let mut seen = Vec::new();
    for _ in 0..3 {
        game.step_with(&[]);
        let failures = game.resource_mut::<ScriptFailures>().take_calls();
        let failed: Vec<_> = failures.iter().map(|failure| failure.id).collect();
        for failure in &failures {
            assert_eq!(failure.kind, FailureKind::CallLimit);
        }
        seen.push((failed, next(&game, first), next(&game, second)));
    }
    assert_eq!(
        seen,
        [
            (vec![Some(first)], Some(1), Some(0)),
            (vec![Some(second)], Some(1), Some(2)),
            (vec![Some(first)], Some(3), Some(2)),
        ]
    );
    // A restored unit is due at most its period, here 1 tick, after the tick the match runs
    // next, as a think sets its next a period on; a later tick, which would keep its AI from
    // thinking, fails the check.
    let now = game.resource::<SimTick>().start();
    let entity = game.unit_entity(first);
    let holds = |next: NextThink| next.check(&game, entity);
    assert!(holds(NextThink::FIRST) && holds(NextThink::new(now.after(Ticks::new(1)))));
    assert!(!holds(NextThink::new(now.after(Ticks::new(2)))));
}

#[test]
fn a_walker_goes_back_to_its_path_after_a_chase() {
    let waypoints = [
        Vec3::from((0, 0, 0)),
        Vec3::from((4, 0, 0)),
        Vec3::from((4, 0, 4)),
    ];
    let mut game = orders_match_with_paths(Paths::new([("mid", &waypoints[..])]));
    let chaser = armed(
        &mut game,
        combatant(100, 1, 1, 5, 0).on_death(OnDeath::Stay),
        Some(meter()),
    );
    let prey = armed(&mut game, still_target(100), None);
    let walker = (
        OnPath::new(PathId::new(0)),
        PathWalker::start(PathEnd::Start, lone()),
    );
    let chaser = Spawn::of(chaser, (0, 0, 0)).parts(walker).place(&mut game);
    let prey = Spawn::of(prey, (1, 0, 3))
        .team(Team::new(1))
        .place(&mut game);

    // A meter towards the second waypoint, then towards the prey until it is a meter away.
    game.step_with(&[]);
    assert_eq!(game.part::<Position>(chaser).get(), Vec3::from((1, 0, 0)));
    ProgressDues::change_unit(&mut game, chaser, |progress, dues| {
        progress.set_attack_target(Some(AttackTarget::ordered(prey)), dues);
    });
    game.run_until(4);
    assert_eq!(game.part::<Position>(chaser).get(), Vec3::from((1, 0, 2)));
    assert_eq!(game.part::<Destination>(chaser).get(), None);

    // The prey goes; in tick 4 the chaser drops it, and in tick 5 walks back to the second
    // waypoint, which it never reached, not on to the third.
    let entity = game.unit_entity(prey);
    game.despawn(entity);
    game.run_until(6);
    assert_eq!(game.part::<ActionProgress>(chaser).attack_target(), None);
    assert_eq!(
        game.part::<Destination>(chaser).get(),
        Some(Vec3::from((4, 0, 0)))
    );
}

#[test]
fn a_path_walker_that_arrives_short_of_its_waypoint_waits_there() {
    // A path from (0.5, 1.5) to (6.5, 1.5) on 8 by 3 cells of 1 m, walled off by towers of
    // 0.5 m down column 4, each blocking its own cell: a walker with no body, on the first
    // waypoint as it spawns, walks to the nearest cell it reaches, (3.5, 1.5), 3 m on, in
    // ticks 0 to 2. There it waits, with no destination: it never asks for the route again.
    let half = Num::HALF;
    let place = |x: i64, z: i64| Vec3::new(Num::int(x) + half, Num::ZERO, Num::int(z) + half);
    let waypoints = [place(0, 1), place(6, 1)];
    let mut game = orders_match_with_paths(Paths::new([("mid", &waypoints[..])]));
    let bounds = Bounds::new([Num::int(0), Num::int(0)], [Num::int(8), Num::int(3)]).unwrap();
    let ground = Walker {
        layer: Layer::FIRST,
        radius: Num::ZERO,
    };
    Navigation::load_pathing(&mut game, Grid::new(Num::ONE, bounds).unwrap(), [ground]);
    let tower = Units::load_next_type(&mut game, &UnitTypeCore::default());
    Units::give_type(
        &mut game,
        tower,
        BodyForm::new(BodyShape::circle(half).unwrap(), Layer::FIRST),
    );
    let walker_type = armed(
        &mut game,
        combatant(100, 1, 1, 5, 0).on_death(OnDeath::Stay),
        Some(meter()),
    );
    for z in 0..3 {
        Spawn::of(tower, place(4, z)).place(&mut game);
    }
    let walker = (
        OnPath::new(PathId::new(0)),
        PathWalker::start(PathEnd::Start, lone()),
    );
    let walker = Spawn::of(walker_type, waypoints[0])
        .parts(walker)
        .place(&mut game);
    game.run_until(3);
    assert_eq!(game.part::<Position>(walker).get(), place(3, 1));
    let entity = game.unit_entity(walker);
    let changed = |game: &Match| {
        let unit = game.entity(entity);
        let route = unit.get_ref::<Route>().unwrap().last_changed();
        (route, unit.get_ref::<Destination>().unwrap().last_changed())
    };
    let arrived = changed(&game);
    game.run_until(6);
    assert_eq!(game.part::<Destination>(walker).get(), None);
    assert_eq!(changed(&game), arrived);
}

#[test]
fn a_monster_pulled_past_its_leash_walks_home_ignoring_its_attacker_and_heals() {
    let mut game = orders_match();
    let half = Num::HALF;
    let params = [
        ("leash_range", meters(8)),
        ("home_slack", Scalar::Decimal(half)),
        ("aggro_window_ms", Scalar::Int(5000)),
    ];
    let camp = Orders::ai_type(&mut game, &["camp"], &params, Some(CAMP_AI));
    let home = Vec3::from((0, 0, 0));
    Units::give_type(&mut game, camp, MoveStep::new(half).unwrap());
    let camp = arm(
        &mut game,
        camp,
        combatant(100, 1, 1, 5, 0).on_death(OnDeath::Stay),
    );
    let hero = armed(&mut game, fighter_stats(), Some(meter()));
    let monster = Spawn::of(camp, home).place(&mut game);
    let hero = Spawn::of(hero, (2, 0, 0))
        .team(Team::new(1))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    assert_eq!(monster.get(), 0);
    let resets = |game: &Match| game.try_part::<Resetting>(monster).is_some();

    // The hero strikes 30 in ticks 2 and 7, then runs from tick 8, a meter a tick. The monster,
    // thinking every 8 ticks, attacks it from tick 8 and follows at half a meter a tick: 4 m out
    // by its think in tick 16, 8 in tick 24, and 12, past its leash of 8, in tick 32: it resets.
    game.step_with(&[(PlayerSlot::new(0), &attack(hero, monster))]);
    game.run_until(8);
    game.step_with(&[(PlayerSlot::new(0), &move_to(hero, 30, 0))]);
    while game.now().get() < 32 {
        game.step_with(&[]);
    }
    assert_eq!(
        game.part::<ActionProgress>(monster).attack_target(),
        Some(hero)
    );
    assert!(!resets(&game));
    game.step_with(&[]);
    assert!(resets(&game));
    assert_eq!(game.part::<Destination>(monster).get(), Some(home));
    assert_eq!(Stats::health(&game, monster), 40);

    // It walks the 12 m home in 24 ticks, to tick 55. At its thinks in ticks 40 and 48, 8 and
    // 4 m out, it attacks the hero that struck it, and the reset ignores the order.
    for _ in 33..=55 {
        game.step_with(&[]);
        assert!(resets(&game));
        assert_eq!(game.part::<ActionProgress>(monster).attack_target(), None);
    }
    assert_eq!(game.part::<Position>(monster).get(), home);
    assert_eq!(Stats::health(&game, monster), 40);
    // Home, its pools fill as tick 56 begins, and its think then takes the hero again.
    game.step_with(&[]);
    assert!(!resets(&game));
    assert_eq!(Stats::health(&game, monster), 100);
    assert_eq!(
        game.part::<ActionProgress>(monster).attack_target(),
        Some(hero)
    );

    // One that dies while it resets stops resetting, and nothing fills its pools.
    let entity = game.unit_entity(monster);
    let mut unit = game.entity_mut(entity);
    unit.get_mut::<Life>().unwrap().take(Num::int(60));
    unit.insert((Resetting, Dead));
    game.step_with(&[]);
    assert!(!resets(&game));
    assert_eq!(Stats::health(&game, monster), 40);
}

#[test]
fn a_walker_ordered_to_move_leaves_its_path_until_it_follows_it_again() {
    let waypoints = [
        Vec3::from((0, 0, 0)),
        Vec3::from((4, 0, 0)),
        Vec3::from((4, 0, 4)),
    ];
    let mut game = orders_match_with_paths(Paths::new([("mid", &waypoints[..])]));
    // To the post while away from it, and back to the path once there.
    let mover = r#"
fn on_think(ctx, unit) {
    let post = ctx.find(unit, unit.position, 50, "allies:post")[0];
    if unit.position.is_within(post.position, 0) {
        ctx.order_follow_path();
    } else {
        ctx.order_move(post.position);
    }
}
"#;
    let walker_type = Orders::ai_type(&mut game, &["walker"], &[], Some(mover));
    let post_type = Orders::ai_type(&mut game, &["post"], &[], None);
    Units::give_type(&mut game, walker_type, meter());
    let walker_type = arm(&mut game, walker_type, still_target(10));
    let post_type = arm(&mut game, post_type, standing());
    let led_type = armed(&mut game, still_target(10), Some(meter()));
    let on_path = || {
        (
            OnPath::new(PathId::new(0)),
            PathWalker::start(PathEnd::Start, lone()),
        )
    };
    let walker = Spawn::of(walker_type, (0, 0, 0))
        .parts(on_path())
        .place(&mut game);
    Spawn::of(post_type, (0, 0, 3)).place(&mut game);
    assert_eq!(walker.get(), 0);

    // It thinks in tick 0, off the path to the post 3 m away, there in tick 2, and stays: the
    // path no longer draws it to its next waypoint. Its think in tick 8 sends it back to it.
    let mut steps = Vec::new();
    for _ in 0..8 {
        game.step_with(&[]);
        steps.push(game.part::<Position>(walker).get());
    }
    let post_at = Vec3::from((0, 0, 3));
    assert_eq!(
        steps,
        [
            Vec3::from((0, 0, 1)),
            Vec3::from((0, 0, 2)),
            post_at,
            post_at,
            post_at,
            post_at,
            post_at,
            post_at
        ]
    );
    assert!(
        game.try_part::<PathWalker>(walker)
            .copied()
            .unwrap()
            .is_left()
    );
    game.step_with(&[]);
    assert!(
        !game
            .try_part::<PathWalker>(walker)
            .copied()
            .unwrap()
            .is_left()
    );
    assert_eq!(
        game.part::<Destination>(walker).get(),
        Some(Vec3::from((4, 0, 0)))
    );

    // A player's move leaves the path too, as every order applies alike: a walker of player 0
    // on the path, ordered off it, walks there and no longer follows the path.
    let parts = (on_path(), Owner::new(PlayerSlot::new(0)));
    let led = Spawn::of(led_type, (0, 0, 0)).parts(parts).place(&mut game);
    game.step_with(&[(PlayerSlot::new(0), &move_to(led, -3, 0))]);
    assert!(game.try_part::<PathWalker>(led).copied().unwrap().is_left());
    assert_eq!(
        game.part::<Destination>(led).get(),
        Some(Vec3::from((-3, 0, 0)))
    );
}

#[test]
fn a_walker_follows_its_path_in_its_direction_and_past_its_end_as_the_path_is_walked() {
    let waypoints = [
        Vec3::from((0, 0, 0)),
        Vec3::from((4, 0, 0)),
        Vec3::from((4, 0, 4)),
    ];
    let paths = Paths::walked([
        ("mid", &waypoints[..], PathWalk::Once),
        ("loop", &waypoints[..], PathWalk::Loop),
        ("beat", &waypoints[..], PathWalk::BackAndForth),
    ]);
    let mut game = orders_match_with_paths(paths);
    let walker = armed(&mut game, still_target(10), Some(meter()));
    let mut walk = |path, from, position, team| {
        let parts = WalkerOnPath::new(PathId::new(path), from, lone());
        Spawn::of(walker, position)
            .team(Team::new(team))
            .parts(parts)
            .place(&mut game)
    };
    let forward = walk(0, PathEnd::Start, (0, 0, 0), 0);
    let backward = walk(0, PathEnd::End, (4, 0, 4), 1);
    let looped = walk(1, PathEnd::Start, (0, 0, 0), 0);
    let beat = walk(2, PathEnd::Start, (0, 0, 0), 0);

    // Each walks a meter a tick along the waypoints in its direction, reaching the last as tick 7
    // ends. In tick 8 the walks once stay; the walk back and forth turns, a meter a tick back
    // towards (4, 0), its waypoint before the last; the loop turns towards the first again.
    let walked: Vec<_> = (0..10)
        .map(|_| {
            game.step_with(&[]);
            [forward, backward, beat].map(|unit| game.part::<Position>(unit).get())
        })
        .collect();
    assert_eq!(
        walked,
        [
            [(1, 0, 0), (4, 0, 3), (1, 0, 0)],
            [(2, 0, 0), (4, 0, 2), (2, 0, 0)],
            [(3, 0, 0), (4, 0, 1), (3, 0, 0)],
            [(4, 0, 0), (4, 0, 0), (4, 0, 0)],
            [(4, 0, 1), (3, 0, 0), (4, 0, 1)],
            [(4, 0, 2), (2, 0, 0), (4, 0, 2)],
            [(4, 0, 3), (1, 0, 0), (4, 0, 3)],
            [(4, 0, 4), (0, 0, 0), (4, 0, 4)],
            [(4, 0, 4), (0, 0, 0), (4, 0, 3)],
            [(4, 0, 4), (0, 0, 0), (4, 0, 2)],
        ]
        .map(|units| units.map(Vec3::from))
    );
    let looping = game.part::<PathWalker>(looped);
    assert_eq!((looping.next(), looping.walks_from()), (0, PathEnd::Start));
    let beating = game.part::<PathWalker>(beat);
    assert_eq!((beating.next(), beating.walks_from()), (1, PathEnd::End));
    // Each reached its last waypoint once, in tick 8, and joined the arrivals by stable id, which
    // no mode answers here.
    let arrivals: Vec<_> = game.resource::<PathArrivals>().0.iter().copied().collect();
    let arrival = |id, path| PathArrival {
        id,
        path: PathId::new(path),
    };
    assert_eq!(
        arrivals,
        [
            arrival(forward, 0),
            arrival(backward, 0),
            arrival(looped, 1),
            arrival(beat, 2)
        ]
    );
}

#[test]
fn every_orders_type_is_state_and_restores() {
    let load = |game: &mut Match| {
        let hero = armed(game, fighter_stats(), Some(meter()));
        let still = armed(game, fighter_stats(), None);
        (hero, still)
    };
    let mut game = orders_match();
    let (hero, still) = load(&mut game);
    let fighter = Spawn::of(hero, (0, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    let still = Spawn::of(still, (9, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    game.step_with(&[(PlayerSlot::new(0), &move_to(fighter, 0, 3))]);
    game.insert_parts(still, Resetting);

    // A restore loads the match's books first: the same types and weapons, in the same order.
    let mut restored = orders_match();
    load(&mut restored);
    Release::restore_into(&game, &mut restored);
    assert_eq!(
        restored.part::<Destination>(fighter).get(),
        Some(Vec3::from((0, 0, 3)))
    );
    assert!(restored.try_part::<Resetting>(still).is_some());
}

/// The payload of a select of `units`, in the order given, as a client may send it, then an order
/// of `directive`.
fn order_to(units: &[StableId], directive: OrdersDirective) -> Vec<u8> {
    let select = Binary::encode(&(Selecting::New, units));
    let order = Binary::encode(&directive);
    Command::encode(&[
        Command {
            to: Addressee::Players,
            body: &select,
        },
        Command {
            to: Addressee::Capability(Capability::Orders),
            body: &order,
        },
    ])
}

#[test]
fn a_move_to_a_group_keeps_its_shape_away_from_its_box_and_shares_one_route_search() {
    // Player 0's walkers at (1, 2), (4, 6) and (2, 3), player 1's at (3, 3), and player 0's unit
    // that does not walk at (0, 0), all named by one order, on a pathing grid with a wall from
    // x = 10 to 12 and z = −4 to 16. The box of player 0's walkers runs from (1, 2) to (4, 6),
    // center (2.5, 4). A move to (20, 10) sends each to its offset from the center added to it:
    // (18.5, 8), (21.5, 12) and (19.5, 9); a move to (3, 4), inside the box, sends each to (3, 4)
    // itself. The others stay. Past the wall the three plan one search, where three orders of one
    // unit each plan three; (3, 4) each sees, so its route is the line, with no search
    // (04-capabilities/navigation.md, A route in sight is a line).
    let half = |x: i64, z: i64| Vec3::new(Num::HALF * x, Num::ZERO, Num::HALF * z);
    let away = [half(37, 16), half(43, 24), half(39, 18)];
    for (goal, goals, one_each, searched) in [
        ((20, 10), away, false, 1),
        ((3, 4), [Vec3::from((3, 0, 4)); 3], false, 0),
        ((20, 10), [Vec3::from((20, 0, 10)); 3], true, 3),
    ] {
        let mut game = orders_match();
        let bounds = Bounds::new([Num::int(-30); 2], [Num::int(30); 2]).unwrap();
        let walker = Walker {
            layer: Layer::FIRST,
            radius: Num::ZERO,
        };
        let grid = Grid::new(Num::ONE, bounds).unwrap();
        Navigation::load_pathing(&mut game, grid, [walker]);
        let wall = Units::load_next_type(&mut game, &UnitTypeCore::default());
        let body = BodyShape::box_sized([Num::int(2), Num::int(20)]).unwrap();
        Units::give_type(&mut game, wall, BodyForm::new(body, Layer::FIRST));
        let hero = armed(&mut game, still_target(10), Some(meter()));
        let still = armed(&mut game, still_target(10), None);
        Spawn::of(wall, Vec3::from((11, 0, 6))).place(&mut game);
        let walkers = [
            Vec3::from((1, 0, 2)),
            Vec3::from((4, 0, 6)),
            Vec3::from((2, 0, 3)),
        ]
        .map(|at| {
            Spawn::of(hero, at)
                .team(Team::new(0))
                .owner(PlayerSlot::new(0))
                .place(&mut game)
        });
        let other = Spawn::of(hero, (3, 0, 3))
            .team(Team::new(1))
            .owner(PlayerSlot::new(1))
            .place(&mut game);
        let still = Spawn::of(still, (0, 0, 0))
            .team(Team::new(0))
            .owner(PlayerSlot::new(0))
            .place(&mut game);
        let action = OrdersDirective::Move {
            to: GroundPoint {
                x: Num::int(goal.0),
                z: Num::int(goal.1),
            },
        };
        let payload = if one_each {
            let orders = walkers.map(|unit| Order::one(unit, action));
            Order::payload(&orders)
        } else {
            order_to(&[walkers.as_slice(), &[other, still]].concat(), action)
        };
        game.step_with(&[(PlayerSlot::new(0), &payload)]);
        assert_eq!(
            walkers.map(|id| game.part::<Destination>(id).get()),
            goals.map(Some),
            "{goal:?}"
        );
        assert_eq!(game.part::<Destination>(other).get(), None);
        let searches = game.resource::<RoutePlanner>().searches();
        assert_eq!(searches, searched, "{goal:?}");
    }
}

/// The payload of `directive` alone, with no select, to the units its player commands.
fn commanded_to(directive: OrdersDirective) -> Vec<u8> {
    let order = Binary::encode(&directive);
    Command::encode(&[Command {
        to: Addressee::Capability(Capability::Orders),
        body: &order,
    }])
}

/// The payload of a select alone, of `selecting` and `units`.
fn select_alone(selecting: Selecting, units: &[StableId]) -> Vec<u8> {
    let select = Binary::encode(&(selecting, units));
    Command::encode(&[Command {
        to: Addressee::Players,
        body: &select,
    }])
}

#[test]
fn a_select_commands_what_its_player_controls_and_an_order_the_units_commanded_at_its_place() {
    // Players 0 and 1, whose entities hold what they command; player 0's heroes at (0, 0) and
    // (2, 0), the second dead, and player 1's at (4, 2), on no wall; heroes walk 1 m a tick
    // (04-capabilities/control.md, A select holds what its player controls).
    let mut game = orders_match();
    Players::spawn(&mut game, 2, 0);
    let TwoHeroes { first, second } = TwoHeroes::place(&mut game);
    let hero = *game.part::<UnitType>(first);
    let dead = Spawn::of(hero, (2, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    game.insert_parts(dead, Dead);
    let commanded = |game: &Match| -> Vec<StableId> {
        let player = StableId::of_player(PlayerSlot::new(0));
        game.part::<CommandedUnits>(player).get().to_vec()
    };
    let to = |x: i64, z: i64| OrdersDirective::Move {
        to: GroundPoint {
            x: Num::int(x),
            z: Num::int(z),
        },
    };
    // No unit, units out of order and a unit twice select nothing, so their orders command none,
    // and each select is a body the players do not decode (02-engine-core.md, A command nothing
    // reads is counted).
    let refused = [UnreadCommand {
        player_slot: PlayerSlot::new(0),
        cause: UnreadCause::Undecodable(Addressee::Players),
    }];
    for units in [vec![], vec![second, first], vec![first, first]] {
        let unread = game.step_with_unread(&[(PlayerSlot::new(0), &order_to(&units, to(0, 5)))]);
        assert_eq!(unread, refused, "{units:?}");
        assert_eq!(game.part::<Destination>(first).get(), None, "{units:?}");
        assert_eq!(commanded(&game), [], "{units:?}");
    }
    // A select of its two, the other player's and an id no unit holds keeps its own two, the
    // dead one among them, as a dead hero still learns and buys.
    let unheld = game.resource_mut::<IdAllocator>().allocate();
    let named = [first, second, dead, unheld];
    assert!(named.is_sorted());
    game.step_with(&[(PlayerSlot::new(0), &order_to(&named, to(0, 5)))]);
    assert_eq!(commanded(&game), [first, dead]);
    assert_eq!(
        game.part::<Destination>(first).get(),
        Some(Vec3::from((0, 0, 5)))
    );
    assert_eq!(game.part::<Destination>(second).get(), None);

    // In one tick, an order with no select, then a select of a fourth hero and an order: the
    // first goes to the units commanded before the select, the second to the fourth alone, and
    // the tick ends with the fourth commanded (04-capabilities/control.md, An order goes to the
    // units commanded at its place).
    let fourth = Spawn::of(hero, (6, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    game.step_with(&[
        (PlayerSlot::new(0), &commanded_to(to(0, 9))),
        (PlayerSlot::new(0), &order_to(&[fourth], to(6, 9))),
    ]);
    assert_eq!(
        game.part::<Destination>(first).get(),
        Some(Vec3::from((0, 0, 9)))
    );
    assert_eq!(
        game.part::<Destination>(fourth).get(),
        Some(Vec3::from((6, 0, 9)))
    );
    assert_eq!(commanded(&game), [fourth]);
    // A select that continues one adds its units, and an order then goes to all of them; a
    // select refused leaves them.
    let unread = game.step_with_unread(&[
        (PlayerSlot::new(0), &select_alone(Selecting::More, &[first])),
        (
            PlayerSlot::new(0),
            &select_alone(Selecting::New, &[first, first]),
        ),
        (PlayerSlot::new(0), &commanded_to(OrdersDirective::Stop)),
    ]);
    assert_eq!(unread, refused);
    assert_eq!(commanded(&game), [first, fourth]);
    assert_eq!(game.part::<Destination>(first).get(), None);
    assert_eq!(game.part::<Destination>(fourth).get(), None);
}

#[test]
fn a_group_moves_by_one_select_and_one_order_or_by_a_select_split_past_one_payload() {
    // Player 0's heroes on a grid of 2 m from (0, 0), 50 a row, and one move of them all to
    // (100, 100) (04-capabilities/control.md, A player's orders go to its commanded units).
    let group = |count: i32| {
        let mut game = orders_match();
        let hero = armed(&mut game, fighter_stats(), Some(meter()));
        let units: Vec<StableId> = (0..count)
            .map(|at| {
                let place = (2 * (at % 50), 0, 2 * (at / 50));
                Spawn::of(hero, place)
                    .team(Team::new(0))
                    .owner(PlayerSlot::new(0))
                    .place(&mut game)
            })
            .collect();
        let order = Order {
            units: OrderUnits::new(&units).unwrap(),
            directive: Directive::Orders(OrdersDirective::Move {
                to: GroundPoint {
                    x: Num::int(100),
                    z: Num::int(100),
                },
            }),
        };
        let mut payloads = OrderPayloads::default();
        assert!(order.write_payloads(1024, &mut payloads));
        let lengths: Vec<usize> = payloads.iter().map(<[u8]>::len).collect();
        let inputs: Vec<(PlayerSlot, &[u8])> = payloads
            .iter()
            .map(|payload| (PlayerSlot::new(0), payload))
            .collect();
        game.step_with(&inputs);
        let walking = units
            .iter()
            .filter(|&&unit| game.part::<Destination>(unit).get().is_some())
            .count();
        (units, lengths, walking)
    };
    // 300 heroes take ids 0 to 299: 128 of 1 byte and 172 of 2, 472 bytes, so the select's body,
    // its kind and its count of 2 bytes besides, is 475 bytes, and its command 478 with its
    // addressee and its length of 2 bytes; the move, its variant and two coordinates of 100 m of
    // 5 bytes each, is 11, its command 14; with the count of commands, one payload of 493 bytes,
    // within the LAN terms' 1,024, and every hero walks.
    let (units, lengths, walking) = group(300);
    assert_eq!((units[0].get(), units[299].get()), (0, 299));
    assert_eq!(lengths, [493]);
    assert_eq!(walking, 300);
    // 700 heroes' ids take 128 + 2 × 572 = 1,272 bytes, past one payload: the select splits in
    // two, and every hero walks as the second's order commands them all. A first part of k ids,
    // k past 128, is 128 + 2(k − 128) bytes of ids and 7 besides, 2k − 121, so it holds 572 ids
    // in 1,023 bytes; the last 128 ids' 256 bytes make a body of 259 with the
    // select's kind and its count of 2 bytes, a command of 262, and, with the move's 14 and the
    // count of commands, a payload of 277.
    let (_, lengths, walking) = group(700);
    assert_eq!(lengths, [1023, 277]);
    assert_eq!(walking, 700);
}

#[test]
fn a_stop_ends_what_is_under_way_and_stands_the_unit_off_its_path() {
    // A walker on its path, with an attack target and an attack in its windup, stops: it drops
    // the target, the attack and the destination, and leaves the path; the stop of another
    // player's unit does nothing.
    let waypoints = [Vec3::from((0, 0, 0)), Vec3::from((8, 0, 0))];
    let mut game = orders_match_with_paths(Paths::new([("mid", &waypoints[..])]));
    let walker_type = armed(&mut game, fighter_stats(), Some(meter()));
    let target = armed(&mut game, still_target(1000), None);
    let parts = (
        OnPath::new(PathId::new(0)),
        PathWalker::start(PathEnd::Start, lone()),
        Owner::new(PlayerSlot::new(0)),
    );
    let walker = Spawn::of(walker_type, (0, 0, 0))
        .parts(parts)
        .place(&mut game);
    let target = Spawn::of(target, (1, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    ProgressDues::change_unit(&mut game, walker, |progress, dues| {
        progress.set_attack_target(Some(AttackTarget::ordered(target)), dues);
    });
    game.step_with(&[]);
    assert!(Orders::strikes_at(&game, walker).is_some());
    let stop = order_to(&[walker], OrdersDirective::Stop);
    game.step_with(&[(PlayerSlot::new(1), &stop)]);
    assert!(Orders::strikes_at(&game, walker).is_some());
    game.step_with(&[(PlayerSlot::new(0), &stop)]);
    assert_eq!(game.part::<ActionProgress>(walker).attack_target(), None);
    assert_eq!(game.part::<ActionProgress>(walker).in_progress(), None);
    assert_eq!(game.part::<Destination>(walker).get(), None);
    assert!(game.try_part::<PathWalker>(walker).unwrap().is_left());
    let place = game.part::<Position>(walker).get();
    game.step_with(&[]);
    assert_eq!(game.part::<Position>(walker).get(), place);
    assert_eq!(game.part::<ActionProgress>(walker).attack_target(), None);
    // A second stop finds no destination to drop, and leaves it untouched, as a write would
    // replicate an avatar's.
    let entity = game.unit_entity(walker);
    let changed = |game: &Match| {
        let unit = game.entity(entity);
        unit.get_ref::<Destination>().unwrap().last_changed()
    };
    let before = changed(&game);
    game.step_with(&[(PlayerSlot::new(0), &stop)]);
    assert_eq!(changed(&game), before);
}
