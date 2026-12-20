use std::num::NonZeroU64;

use bevy_ecs::change_detection::DetectChanges;
use campfire_actions::{
    ActionBook, ActionProgress, ActionRange, ActionSlots, ActionTarget, AttackAim, AttackTarget,
    InProgress, OrderPhase, ProgressDues, SlotAim, SlotKind, SlotsMut, TimedSlots,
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
use campfire_geometry::{Bounds, Grid, Polygon};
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
    ScriptedCommands, Selecting,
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
    BodyForm, BodyShape, Dead, Deck, Destination, GroundPoint, Layer, Life, MapRegion, MatchDecks,
    MoveStep, Owner, RegionBook, SeenBy, UnitTypeCore, Units, UnitsWorld, WalkGoal,
};
use campfire_values::{
    PackagePath, PathId, Rank, RegionId, Scalar, ScriptSource, Team, TeamSet, UnitType,
};
use campfire_visibility::{OutView, SettingValue};
use campfire_vision::Vision;

use crate::{arm, combatant};

mod acquire;
mod beacons;
mod groups;
mod guard;
mod hunt;
mod player_orders;
mod retaliation;
mod think;
mod walks;
mod wander;
mod withdraw;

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

/// The region of the rectangle from `[x, z]` `min` to `max`.
fn block(min: [i64; 2], max: [i64; 2]) -> MapRegion {
    let corners = [min, [max[0], min[1]], max, [min[0], max[1]]];
    let area = Polygon::new(corners.map(|corner| corner.map(Num::int)));
    MapRegion::new(area.unwrap(), false)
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

/// The orders the last tick dropped, each untaken, with its unit and its cause.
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
