use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::QueryData;
use bevy_ecs::world::World;
use campfire_actions::{
    ActionProgress, ActionSlots, ActionTarget, AttackAim, AttackTarget, ProgressDues,
};
use campfire_common::Tick;
use campfire_geometry::Bounds;
use campfire_math::{Distance, Num, Vec3};
use campfire_navigation::{Party, PathWalker, Progress, Route, RouteAsk, RouteMut};
use campfire_sim::{
    Position, SimComponent, StableId, TimedKept, TimedProcess, TimedRuns, UnitDues,
};
use campfire_states::{Replication, SentPredicted};
use campfire_units::{
    BuildTarget, Destination, GroundPoint, OrderKind, Owner, SpawnPoint, UnitEntity, UnitOrdered,
    WalkGoal, WalkPace,
};
use campfire_values::RegionId;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::attack_move::AttackMove;
use crate::formation::{Formation, FormationPlace};
use crate::guard::{Guard, GuardSpan, GuardTargets};
use crate::hunt::Hunt;
use crate::resetting::Resetting;
use crate::stance_data::{StanceData, StanceMoves};
use crate::unit_stance::UnitStance;
use crate::wander_about::WanderAbout;
use crate::waypoints::Waypoints;

/// An order to one unit, as every source gives it once it checked it: a player's command, a
/// bot's input, or an order an AI call queued for the unit that thinks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitOrder {
    /// Drop the target, and walk to the ground point `x`, `z` off any path, as one of `party`
    /// when a group moves, at most at `pace` a tick when a formation moves.
    Move {
        x: Num,
        z: Num,
        party: Option<Party>,
        pace: Option<Distance>,
    },
    /// Aim at the ground point `x`, `z`, which no walk takes and which changes nothing of the
    /// unit's own: what the unit drives goes there, or its orbit's mark does
    /// (04-capabilities/production.md, A tied unit may be driven; 04-capabilities/airfields.md, An
    /// orbit fires at its mark).
    Aim { x: Num, z: Num },
    /// Attack what `aim` names: a living enemy, a forced unit or a point of the ground within the
    /// world's bounds, that a weapon of the unit selects.
    Attack { aim: AttackAim },
    /// Walk as a move does, the scan of a unit that scans looking on the way.
    AttackMove {
        x: Num,
        z: Num,
        party: Option<Party>,
    },
    /// Start the action in `slot`, a cast or a train, at `target`, in place of an action not
    /// resolved yet.
    Slot { slot: u8, target: ActionTarget },
    /// Drop the target, and walk the path again.
    FollowPath,
    /// Drop the target, walk to the spawn place off any path, and take no order until there.
    Reset,
    /// End what is under way, drop the target and the destination, and stand off any path.
    Stop,
    /// Build with the build in `slot` at `target`, off any path; the build walks the unit.
    Build { slot: u8, target: BuildTarget },
    /// Gather with the gather in `slot` at `target`, a node, or a drop-off for the load it
    /// carries, off any path; the loop walks the unit.
    Gather { slot: u8, target: StableId },
    /// Repair the unit `target`, off any path; the repair walks the unit
    /// (04-capabilities/production.md, Repair is a builder's own).
    Repair { target: StableId },
    /// Dock at the dock `target`, off any path; the dock order walks the unit
    /// (04-capabilities/production.md, A dock mends one unit at a time).
    Dock { target: StableId },
    /// Use the object `target`, which `interaction` starts in the use slot the object's users
    /// give the unit, as `Slot` starts an action.
    Use { target: StableId },
    /// Enter the container `target`, which `interaction` starts in the use slot as a use.
    Enter { target: StableId },
    /// Let `rider` out of the unit, which `interaction` does; the unit keeps what it does.
    Exit { rider: StableId },
    /// Let every rider out of the unit, which `interaction` does; the unit keeps what it does.
    Evacuate,
    /// Append the ground point `x`, `z` to the path of a unit on a move, or else move there as
    /// `Move` does, alone.
    Waypoint { x: Num, z: Num },
    /// Take `place` in a formation, or leave the one it holds for none; the unit keeps what it
    /// does.
    Formation { place: Option<FormationPlace> },
    /// Drop the target, walk to the ground point `x`, `z` off any path, and guard it, taking
    /// `targets` over `span`, until another order; a sweep an effect alone gives
    /// (04-capabilities/control.md, A guard may sweep an area).
    Guard {
        x: Num,
        z: Num,
        targets: GuardTargets,
        span: GuardSpan,
    },
    /// End what is under way, drop the target and the destination, stand off any path, and seek
    /// the nearest enemy anywhere until another order (04-capabilities/control.md, A hunt seeks
    /// the nearest enemy anywhere), or within `region` until it holds none
    /// (04-capabilities/control.md, A guard or a hunt may keep to a region).
    Hunt { region: Option<RegionId> },
    /// End what is under way, drop the target and the destination, stand off any path, and wander
    /// about where the unit stands until another order (04-capabilities/control.md, A wander may
    /// be ordered about a place).
    Wander,
}

/// The parts of a unit that an order reads and changes: where it stands and where it spawned, its
/// actions' progress, the path it walks, where it walks to, and its route there.
#[derive(Debug, QueryData)]
#[query_data(mutable, derive(Debug))]
pub(crate) struct OrderedUnit {
    pub(crate) entity: Entity,
    pub(crate) id: &'static StableId,
    pub(crate) position: &'static Position,
    pub(crate) spawn: Option<&'static SpawnPoint>,
    pub(crate) underway: Option<&'static mut ActionProgress>,
    pub(crate) walker: Option<&'static mut PathWalker>,
    pub(crate) destination: Option<&'static mut Destination>,
    pub(crate) route: Option<RouteMut>,
    pub(crate) progress: Option<&'static mut Progress>,
    pub(crate) attack_move: Option<&'static mut AttackMove>,
    pub(crate) held: Option<&'static mut HeldOrder>,
    pub(crate) waypoints: Option<&'static mut Waypoints>,
    pub(crate) formation: Option<&'static mut Formation>,
    pub(crate) pace: Option<&'static mut WalkPace>,
    pub(crate) stance: Option<&'static UnitStance>,
    pub(crate) owner: Option<&'static Owner>,
}

/// The indexes an order pushes its unit into: of its actions' progress, of its route's ask, of
/// the units that attack-move, of the units that hold an order, and of the units on a move.
#[derive(Debug)]
pub(crate) struct OrderDues<'a> {
    pub(crate) progress: ProgressDues<'a>,
    pub(crate) routes: UnitDues<'a, Route>,
    pub(crate) goals: UnitDues<'a, AttackMove>,
    pub(crate) held: UnitDues<'a, HeldOrder>,
    pub(crate) paths: UnitDues<'a, Waypoints>,
}

/// An order a unit took now, which whoever gave it announces: the one place that marks a reset,
/// keeps the guard, the hunt and the wander the order leaves and triggers `UnitOrdered`, so an order given once
/// its wind-down ended is announced as one given at once (04-capabilities/control.md, A given order
/// is an event).
#[derive(Debug, Clone, Copy)]
pub(crate) struct GivenOrder {
    entity: Entity,
    id: StableId,
    order: UnitOrder,
    kind: OrderKind,
    /// The guard the order leaves the unit, none for one that keeps its own.
    guard: Option<Guard>,
    /// The hunt the order leaves the unit, none for one that keeps its own.
    hunt: Option<Hunt>,
    wander: WanderChange,
}

/// What an order does to the place its unit wanders about.
#[derive(Debug, Clone, Copy)]
enum WanderChange {
    /// The unit keeps what it holds.
    Kept,
    Dropped,
    About(Vec3),
}

impl GivenOrder {
    /// Marks a reset's unit `Resetting`, until it is home, and gives it the guard the order
    /// leaves, then triggers the order as `UnitOrdered`.
    pub(crate) fn announce(self, world: &mut World) {
        let Self {
            entity,
            id,
            order,
            kind,
            guard,
            hunt,
            wander,
        } = self;
        if let Some(guard) = guard {
            Guard::keep(world, id, entity, guard);
        }
        if let Some(hunt) = hunt {
            Hunt::keep(world, id, entity, hunt);
        }
        let mut unit = world.entity_mut(entity);
        match wander {
            WanderChange::Kept => {}
            WanderChange::Dropped if !unit.contains::<WanderAbout>() => {}
            WanderChange::Dropped => {
                unit.remove::<WanderAbout>();
            }
            WanderChange::About(place) => {
                unit.insert(WanderAbout(place));
            }
        }
        if order == UnitOrder::Reset {
            world.entity_mut(entity).insert(Resetting);
        }
        world.trigger(UnitOrdered {
            entity,
            order: kind,
        });
    }
}

impl UnitOrder {
    /// Gives the order, which its source checked, to `unit`, within `bounds`, in `now`: every order
    /// of every source is given here, and what it asks of the capabilities that keep the unit's
    /// loops is the kind of the `GivenOrder` it gives back, which its caller announces. A move, an
    /// attack-move or a reset drops the unit's target and leaves its path until it is told to
    /// follow it again; an attack-move gives a unit that scans its goal, which every other order
    /// drops; a move's point clamps to the bounds, at the unit's height, and a slot's is its aim,
    /// as its check placed it. A group's move asks for its route at once, as one of its party. An
    /// attack on another target cancels one in its windup; a slot's cast or train replaces an
    /// action not resolved yet, or releases the charge of its own slot. A stop ends what is under
    /// way, with nothing spent, drops the target and the destination, and leaves the path; a queue
    /// of trains stays. A build, its point taken into the bounds, and a gather drop the target and
    /// the destination. Every order cuts a channel and ends a cast that walks in range, with its
    /// walk, and an attack cancels a charge; but any order other than a stop that a channel which
    /// winds down takes, or a wind-down, waits in the unit's held order, in place of any held
    /// before, until the wind-down ends, and a stop ends both at once (04-capabilities/actions.md,
    /// A channel with no end). A move or an attack-move, or a waypoint to a unit on no move, starts
    /// a move of no path beyond its point; a waypoint to one on a move appends its point, clamped
    /// to the bounds at the unit's height, to the path, and the unit keeps its walk; any other
    /// order but an exit or an evacuation drops the path (04-capabilities/control.md, Any order
    /// other than a waypoint drops the path; 04-capabilities/control.md, An attack-move may walk a
    /// path). A formation's move walks at its pace, and any other walk an order sets at
    /// the unit's own step; a formation takes the unit's place in it at once, held or not, and is
    /// not announced, as it changes no loop of the unit; an aim is given at once, held or not, and
    /// changes nothing of the unit's but its announce. A guard walks the unit to its point, which
    /// its announce gives it until any other order but an exit, an evacuation or a formation,
    /// scanning first in this tick (04-capabilities/control.md, A guard is a standing order at a
    /// point). What it does to the unit's progress, its route and its path makes the unit due in
    /// `dues`. None for an order it holds, and for a formation.
    /// This order as a unit of `stance` on the path `waypoints` takes it: a move, or a waypoint
    /// that starts one, as an attack-move where its stance walks so, as Zero Hour's mood makes an
    /// attack-move of a computer's move (`AIUpdateInterface::getMoodMatrixActionAdjustment`), and
    /// any other order as it is (04-capabilities/control.md, A unit may hold a stance).
    pub(crate) fn held(self, stance: StanceData, waypoints: Option<&Waypoints>) -> Self {
        if stance.moves == StanceMoves::Move {
            return self;
        }
        match self {
            Self::Move { x, z, party, .. } => Self::AttackMove { x, z, party },
            Self::Waypoint { x, z } if !waypoints.is_some_and(Waypoints::takes_more) => {
                Self::AttackMove { x, z, party: None }
            }
            order => order,
        }
    }

    /// Whether `entity` may hold `self` in `world`, to be given as its wind-down ends, as the
    /// parts it becomes check them: a slot one of its unit's, as the cast it starts reads it, and
    /// its target's point, an attack's aim's and a party's goal within the bound of a place, as
    /// the action and the route they start hold them; a hunt, a guard or a wander the mode keeps,
    /// of a region of the map's. The ground points it names are clamped to the map's bounds as it
    /// is given.
    fn holds_in(self, world: &World, entity: Entity) -> bool {
        let slot_of = |slot| {
            world
                .get::<ActionSlots>(entity)
                .is_some_and(|slots| usize::from(slot) < slots.len())
        };
        match self {
            Self::Slot { slot, target } => slot_of(slot) && target.within_bound(),
            Self::Build { slot, .. } | Self::Gather { slot, .. } => slot_of(slot),
            Self::Attack { aim } => aim.within_bound(),
            Self::Hunt { region } => Hunt::admits(world, region),
            Self::Guard { span, .. } => span.runs_in(world),
            Self::Wander => WanderAbout::admits(world),
            Self::Move { party, .. } | Self::AttackMove { party, .. } => {
                party.is_none_or(|party| party.goal.within_bound())
            }
            Self::Aim { .. }
            | Self::FollowPath
            | Self::Reset
            | Self::Stop
            | Self::Repair { .. }
            | Self::Dock { .. }
            | Self::Use { .. }
            | Self::Enter { .. }
            | Self::Exit { .. }
            | Self::Evacuate
            | Self::Waypoint { .. }
            | Self::Formation { .. } => true,
        }
    }

    pub(crate) fn give(
        self,
        unit: OrderedUnitItem<'_, '_>,
        bounds: &Bounds,
        now: Tick,
        dues: &mut OrderDues<'_>,
    ) -> Option<GivenOrder> {
        let OrderDues {
            progress: dues,
            routes,
            goals,
            held: holds,
            paths,
        } = dues;
        let OrderedUnitItem {
            entity,
            id: &id,
            position: &at,
            spawn,
            mut underway,
            walker,
            mut destination,
            route,
            progress,
            attack_move,
            held,
            mut waypoints,
            formation,
            pace,
            stance: _,
            owner: _,
        } = unit;
        if let Self::Formation { place } = self {
            if let Some(mut formation) = formation {
                formation.set_if_neq(Formation::of(place));
            }
            return None;
        }
        if let Self::Aim { .. } = self {
            return Some(GivenOrder {
                entity,
                id,
                order: self,
                kind: self.kind(bounds, at.get()),
                guard: None,
                hunt: None,
                wander: WanderChange::Kept,
            });
        }
        if let Some(mut held) = held {
            if self == Self::Stop {
                held.drop_order();
            } else if let Some(underway) = &mut underway
                && underway.wind_down(now, dues)
            {
                held.hold(self);
                holds.push(underway.wind_down_until());
                return None;
            }
        }
        if let Some(underway) = &mut underway {
            underway.cut_channel(dues);
            if underway.is_approaching() {
                underway.end(dues);
                if let Some(destination) = &mut destination {
                    Destination::route_to(destination, None);
                }
            }
        }
        let ground = |x, z| bounds.ground_point([x, z], at.get());
        let guard = match self {
            Self::Guard {
                x,
                z,
                targets,
                span,
            } => Some(Guard::at(ground(x, z), targets, span, now)),
            Self::Exit { .. } | Self::Evacuate => None,
            _ => Some(Guard::NONE),
        };
        let hunt = match self {
            Self::Hunt { region } => Some(Hunt::at(now, region)),
            Self::Exit { .. } | Self::Evacuate => None,
            _ => Some(Hunt::NONE),
        };
        let wander = match self {
            Self::Wander => WanderChange::About(at.get()),
            Self::Exit { .. } | Self::Evacuate => WanderChange::Kept,
            _ => WanderChange::Dropped,
        };
        let given = GivenOrder {
            entity,
            id,
            order: self,
            kind: self.kind(bounds, at.get()),
            guard,
            hunt,
            wander,
        };
        if let Some(waypoints) = &mut waypoints {
            match self {
                Self::Waypoint { x, z } if waypoints.takes_more() => {
                    waypoints.append(ground(x, z));
                    return Some(given);
                }
                Self::Move { .. } | Self::AttackMove { .. } | Self::Waypoint { .. } => {
                    debug_assert!(
                        !matches!(self, Self::Waypoint { .. }) || waypoints.path().is_none(),
                        "a waypoint past a path's most points drops at its check"
                    );
                    waypoints.set_if_neq(Waypoints::moving());
                    // Due at once while it is on a move; `walk_on` forgets one that stands.
                    paths.push(Some(Tick::ZERO));
                }
                Self::Exit { .. } | Self::Evacuate => {}
                _ => {
                    waypoints.set_if_neq(Waypoints::NONE);
                }
            }
        }
        if let Some(mut attack_move) = attack_move {
            let goal = match self {
                Self::AttackMove { x, z, .. } => Some(ground(x, z)),
                _ => None,
            };
            attack_move.set_if_neq(AttackMove::to(goal));
            // Due at once while it has a goal; `walk_on` forgets one that walks not.
            goals.push(attack_move.goal().map(|_| Tick::ZERO));
        }
        let to = match self {
            Self::Attack { aim } => {
                if let Some(underway) = &mut underway {
                    underway.cancel_charge();
                    underway.set_attack_target(Some(AttackTarget::ordered(aim)), dues);
                }
                return Some(given);
            }
            Self::Slot { slot, target } => {
                if let Some(underway) = &mut underway {
                    underway.order(slot, target, dues);
                }
                return Some(given);
            }
            Self::Use { .. } | Self::Enter { .. } | Self::Exit { .. } | Self::Evacuate => {
                return Some(given);
            }
            Self::FollowPath => {
                if let Some(underway) = &mut underway {
                    underway.set_attack_target(None, dues);
                }
                if let Some(mut walker) = walker {
                    walker.rejoin();
                }
                return Some(given);
            }
            Self::Move { x, z, .. }
            | Self::AttackMove { x, z, .. }
            | Self::Waypoint { x, z }
            | Self::Guard { x, z, .. } => Some(ground(x, z)),
            Self::Reset => Some(spawn.expect("a unit holds its spawn point").get()),
            Self::Stop | Self::Hunt { .. } | Self::Wander => {
                if let Some(underway) = &mut underway {
                    underway.end(dues);
                }
                None
            }
            Self::Build { .. } | Self::Gather { .. } | Self::Repair { .. } | Self::Dock { .. } => {
                None
            }
            Self::Formation { .. } => unreachable!("a formation was given before any loop"),
            Self::Aim { .. } => unreachable!("an aim was given before any loop"),
        };
        if let Some(underway) = &mut underway {
            underway.set_attack_target(None, dues);
        }
        if let Some(mut walker) = walker {
            walker.leave();
        }
        if let Some(mut destination) = destination {
            Destination::route_to(&mut destination, to);
        }
        if let Some(mut pace) = pace {
            let paced = match (self, to) {
                (
                    Self::Move {
                        pace: Some(step), ..
                    },
                    Some(goal),
                ) => WalkPace::to(goal, step),
                _ => WalkPace::NONE,
            };
            pace.set_if_neq(paced);
        }
        let party = match self {
            Self::Move { party, .. } | Self::AttackMove { party, .. } => party,
            _ => None,
        };
        if let (Some(goal), Some(mut route), Some(mut progress)) = (to, route, progress)
            && party.is_some()
        {
            let ask = RouteAsk {
                goal: WalkGoal::Point(goal),
                tick: now,
                party,
            };
            route.ask(ask, &mut progress, routes);
        }
        Some(given)
    }

    /// What the order asks of the capabilities that keep the unit's loops: a build's, its point
    /// taken into `bounds`, a gather's, aimed at its node from `position`, a repair's, a use's, a
    /// move's, its point taken into `bounds`, or any other's.
    fn kind(self, bounds: &Bounds, position: Vec3) -> OrderKind {
        match self {
            Self::Build { slot, target } => {
                let target = match target {
                    BuildTarget::Point {
                        at: GroundPoint { x, z },
                        angle,
                    } => {
                        let [x, z] = bounds.clamp_ground([x, z]);
                        BuildTarget::Point {
                            at: GroundPoint { x, z },
                            angle,
                        }
                    }
                    site @ BuildTarget::Site(_) => site,
                };
                OrderKind::Build { slot, target }
            }
            Self::Gather { slot, target } => OrderKind::Gather {
                slot,
                node: target,
                from: position,
            },
            Self::Repair { target } => OrderKind::Repair { target },
            Self::Dock { target } => OrderKind::Dock { target },
            Self::Use { target } => OrderKind::Use { target },
            Self::Enter { target } => OrderKind::Enter { target },
            Self::Exit { rider } => OrderKind::Exit { rider },
            Self::Evacuate => OrderKind::Evacuate,
            Self::AttackMove { .. } | Self::Attack { .. } => OrderKind::Attack,
            Self::Move { x, z, .. } => {
                let [x, z] = bounds.clamp_ground([x, z]);
                OrderKind::Move {
                    to: GroundPoint { x, z },
                }
            }
            Self::Aim { x, z } => {
                let [x, z] = bounds.clamp_ground([x, z]);
                OrderKind::Aim {
                    to: GroundPoint { x, z },
                }
            }
            Self::Waypoint { .. }
            | Self::Formation { .. }
            | Self::Guard { .. }
            | Self::Hunt { .. }
            | Self::Wander
            | Self::Slot { .. }
            | Self::FollowPath
            | Self::Reset
            | Self::Stop => OrderKind::Other,
        }
    }
}

/// The order a unit took while its channel winds down, which it runs once the wind-down ends:
/// the last it took, as each replaces the one before; none while it holds none. A slot of each
/// unit with slots, so a hold moves no entity between tables (04-capabilities/actions.md, A channel
/// with no end).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldOrder(Option<UnitOrder>);

impl HeldOrder {
    /// No order held.
    pub const NONE: Self = Self(None);

    /// Holds `order`, in place of any held before it.
    pub(crate) const fn hold(&mut self, order: UnitOrder) {
        self.0 = Some(order);
    }

    /// Drops the order it holds, as a stop does.
    pub(crate) const fn drop_order(&mut self) {
        self.0 = None;
    }

    /// The order it holds.
    pub const fn get(self) -> Option<UnitOrder> {
        self.0
    }
}

impl SimComponent for HeldOrder {
    const NAME: &'static str = "orders.held_order";
    type Host = UnitEntity;

    fn check(&self, world: &World, entity: Entity) -> bool {
        self.0.is_none_or(|order| order.holds_in(world, entity))
    }
}

/// The units that hold an order as their channel winds down: each is due as its wind-down ends,
/// when its order is given, so the orders held go in the order of their ticks, then their units'
/// stable ids, in every world of the same state.
impl TimedProcess for HeldOrder {
    const RUNS: TimedRuns = TimedRuns::EveryRole;
    const KEPT: TimedKept = TimedKept::BySetters;
    type Parts = (&'static Self, Option<&'static ActionProgress>);
    type Books = ();

    fn due((): &(), (held, progress): (&Self, Option<&ActionProgress>)) -> Option<Tick> {
        held.0?;
        progress?.wind_down_until()
    }
}

/// Public, as the order a unit took is, and sent predicted, as a predicting client gives its own
/// units' orders.
impl Replication for HeldOrder {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::unit_order::{HeldOrder, UnitOrder};

    impl HeldOrder {
        /// Holding `order`, as a unit given it in its wind-down does.
        pub const fn holding(order: UnitOrder) -> Self {
            Self(Some(order))
        }
    }
}
