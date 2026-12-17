use std::num::NonZeroU32;

use campfire_actions::{AttackAim, TargetSource};
use campfire_capabilities::Order;
use campfire_common::Tick;
use campfire_harness::MatchUnits;
use campfire_math::{Num, Vec3};
use campfire_orders::{
    Formation, FormationPlace, Guard, GuardPost, GuardTargets, OrdersDirective, Waypoints,
};
use campfire_package::ModePackages;
use campfire_players::OrderUnits;
use campfire_sim::StableId;
use campfire_units::{Body, GroundPoint, MoveStep, SeenBy, WalkPace};
use campfire_values::Team;

use crate::failure::CheckFailure;
use crate::match_play::{BaseStarts, MatchPlay, PlayTools, PlayWalk, STEP_LIMIT};
use crate::pins::{OrdersSteps, OrdersTicks};

/// America's units the play orders, and GLA's.
const CRUSADER: &str = "americatankcrusader";
const HUMVEE: &str = "americavehiclehumvee";
const REBEL: &str = "glainfantryrebel";

/// The beacon of the rules package's `[beacons]`.
const BEACON: &str = "multiplayerbeacon";

/// Where player 1 places its beacons, `[x, z]` meters from player 2's start, one more than the
/// most it holds, so its last is refused.
const BEACONS_AT: [[i64; 2]; 4] = [[-60, 0], [60, 0], [0, -60], [0, 60]];

/// Where the play's units go, `[x, z]` meters from the middle of the two starts, in the open ground
/// between the map's ridges, as the combat play's. The Crusaders stand 100 m apart on one line west
/// of the middle, so each scatters along it, and the Humvee waits 60 m south of their middle. The
/// first Crusader's path turns twice and ends at the post it guards, 300 m along x from the point
/// the formation takes the second to, past its gun of 150 m, so the guard alone meets the rush; the
/// second fires at the ground 100 m south of where its scatter left it, within its gun.
const CRUSADERS_AT: [[i64; 2]; 2] = [[-400, 0], [-300, 0]];
const HUMVEE_AT: [i64; 2] = [-350, 60];
const PATH: [[i64; 2]; 3] = [[-350, -60], [-200, 0], [-100, 0]];
const GROUND_OFFSET: [i64; 2] = [0, 100];
const FORMATION_TO: [i64; 2] = [-400, 30];

/// The orders play on Tournament Desert (04-capabilities/control.md, Scatter steps each unit away
/// from the group's center; 04-capabilities/control.md, A waypoint appends a move;
/// 04-capabilities/combat.md, An aim at the ground holds until another order;
/// 04-capabilities/control.md, A formation keeps its offsets at its slowest pace;
/// 04-capabilities/control.md, The guard's scan replaces the idle scan; 09-zero-hour.md, A play
/// walks its units out of the base starts): player 1, America, and player 2, GLA, each from its
/// base start, ordered nothing but the play's orders. Two Crusaders scatter; the first walks a path
/// of a move and two waypoints; the second fires twice at the ground; it and a Humvee make a
/// formation, move in it and break it; the first guards the end of its path against two Rebels
/// that rush it, kills them and walks back to its post; and player 1 places a beacon past its most
/// in player 2's base, which its team alone sees, and removes them (04-capabilities/control.md,
/// Beacons).
#[derive(Debug)]
pub(crate) struct OrdersPlay;

/// The units the play orders, of their players' base starts.
#[derive(Debug, Clone, Copy)]
struct OrdersUnits {
    crusaders: [StableId; 2],
    humvee: StableId,
    rebels: [StableId; 2],
}

impl OrdersPlay {
    /// Plays the orders in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<OrdersSteps> {
        let played =
            BaseStarts::AMERICA_GLA.play(packages, rate, tools, |play, _| Self::steps(play));
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick.
    fn steps(play: &mut MatchPlay<'_>) -> Result<OrdersSteps, CheckFailure> {
        play.step();
        let units = OrdersUnits::of(play)?;
        let (one, two) = (play.start(1)?, play.start(2)?);
        let at = |[x, z]: [i64; 2]| GroundPoint {
            x: (one.x + two.x) / Num::int(2) + Num::int(x),
            z: (one.z + two.z) / Num::int(2) + Num::int(z),
        };
        let walk = |unit, to| PlayWalk {
            player_slot: 0,
            unit,
            to: at(to),
        };
        // One at a time, so none gives up its walk behind another that blocks its way.
        play.walk(&[walk(units.crusaders[0], CRUSADERS_AT[0])])?;
        play.walk(&[walk(units.crusaders[1], CRUSADERS_AT[1])])?;
        play.walk(&[walk(units.humvee, HUMVEE_AT)])?;

        let apart = |play: &MatchPlay<'_>| {
            let units_of = MatchUnits::of(play.game());
            let [first, second] = units.crusaders.map(|crusader| units_of.position(crusader));
            second.ground_offset(first).length()
        };
        let before = apart(play);
        play.order(&[Self::group(&units.crusaders, OrdersDirective::Scatter)]);
        let scatter = play.step_until("the scatter's end", |play| {
            units
                .crusaders
                .iter()
                .all(|&crusader| play.destination(crusader).is_none())
        })?;
        let spread = apart(play) - before;

        let crusader = units.crusaders[0];
        let path = PATH.map(at);
        play.order(&[Order::one(crusader, OrdersDirective::Move { to: path[0] })]);
        play.step();
        for &to in &path[1..] {
            play.order(&[Order::one(crusader, OrdersDirective::Waypoint { to })]);
            play.step();
        }
        let mut goals: Vec<Vec3> = Vec::with_capacity(path.len());
        let mut ticks = u64::try_from(path.len()).expect("a path of three points");
        loop {
            match play.destination(crusader) {
                Some(goal) if goals.last() != Some(&goal) => goals.push(goal),
                Some(_) => {}
                None if Self::path(play, crusader).is_none() => break,
                None => {}
            }
            if ticks == STEP_LIMIT || goals.len() > path.len() {
                return Err(CheckFailure::NoStep("the path's end"));
            }
            play.step();
            ticks += 1;
        }
        let waypoints = ticks;
        let ground = |point: Vec3| GroundPoint {
            x: point.x,
            z: point.z,
        };
        let walked = goals.iter().map(|&goal| ground(goal)).eq(path);
        let post = ground(MatchUnits::of(play.game()).position(crusader));
        let left = Self::left(play, crusader, path[2]);

        let gunner = units.crusaders[1];
        let from = MatchUnits::of(play.game()).position(gunner);
        let [x, z] = GROUND_OFFSET.map(Num::int);
        let target = GroundPoint {
            x: from.x + x,
            z: from.z + z,
        };
        let shots = Self::shots(play, gunner, target)?;
        let aimed = matches!(
            play.progress(gunner).attack_target(),
            Some(AttackAim::Ground(point)) if ground(point) == target
        ) && play.destination(gunner).is_none();
        play.order(&[Order::one(gunner, OrdersDirective::Stop)]);
        play.step();

        let pair = [gunner, units.humvee];
        let offset = |play: &MatchPlay<'_>| {
            let units_of = MatchUnits::of(play.game());
            let [first, second] = pair.map(|unit| units_of.position(unit));
            second.ground_offset(first)
        };
        let shape = offset(play);
        play.order(&[Self::group(&pair, OrdersDirective::Formation)]);
        play.step();
        let formed = pair
            .iter()
            .all(|&unit| Self::formation(play, unit).is_some());
        let goal = at(FORMATION_TO);
        play.order(&[Self::group(&pair, OrdersDirective::Move { to: goal })]);
        play.step();
        let slowest = pair
            .map(|unit| Self::step_of(play, unit))
            .into_iter()
            .flatten()
            .min();
        let paced = pair
            .iter()
            .all(|&unit| Self::pace(play, unit) == slowest && slowest.is_some());
        let mut arrived = [None; 2];
        for ticks in 2..=STEP_LIMIT {
            play.step();
            for (arrived, &unit) in arrived.iter_mut().zip(&pair) {
                if arrived.is_none() && play.destination(unit).is_none() {
                    *arrived = Some(ticks);
                }
            }
            if arrived.iter().all(Option::is_some) {
                break;
            }
        }
        let [Some(gunner_arrived), Some(humvee_arrived)] = arrived else {
            return Err(CheckFailure::NoStep("the formation's goal"));
        };
        let kept = offset(play) == shape;
        play.order(&[Self::group(&pair, OrdersDirective::Formation)]);
        play.step();
        let broke = pair
            .iter()
            .all(|&unit| Self::formation(play, unit).is_none());

        play.order(&[Order::one(
            crusader,
            OrdersDirective::Guard {
                at: post,
                targets: GuardTargets::All,
            },
        )]);
        play.step();
        let rush = units
            .rebels
            .map(|rebel| Order::one(rebel, OrdersDirective::Move { to: post }));
        play.order_as(1, &rush);
        let taken = play.step_until("the guard's target", |play| {
            let progress = play.progress(crusader);
            progress.target_source() == Some(TargetSource::Order)
                && units
                    .rebels
                    .iter()
                    .any(|&rebel| progress.attack_target() == Some(AttackAim::Enemy(rebel)))
        })?;
        let killed = taken
            + play.step_until("the rush's death", |play| {
                units.rebels.iter().all(|&rebel| play.dead(rebel))
            })?;
        let back = killed
            + play.step_until("the guard's return", |play| {
                play.progress(crusader).attack_target().is_none()
                    && play.destination(crusader).is_none()
                    && Self::left(play, crusader, post) == Num::ZERO
            })?;
        let guarding = Self::guard(play, crusader).is_some_and(|guard| ground(guard.at) == post);
        let beacons = Self::beacons(play, two)?;
        Ok(OrdersSteps {
            ticks: OrdersTicks {
                scatter,
                waypoints,
                shots,
                formation: [gunner_arrived, humvee_arrived],
                guard: [taken, killed, back],
            },
            spread,
            radius: Self::radius(play, units.crusaders[0])?,
            walked,
            left,
            aimed,
            formed,
            paced,
            kept,
            broke,
            guarding,
            beacons,
        })
    }

    /// Has player 1 place a beacon at each of `BEACONS_AT` from `base` in one tick, then remove
    /// those it holds: how many it holds, how many its team and player 2's see, and how many it
    /// holds once it removed them.
    fn beacons(play: &mut MatchPlay<'_>, base: Vec3) -> Result<[usize; 4], CheckFailure> {
        let places = BEACONS_AT.map(|[x, z]| Order {
            units: OrderUnits::NONE,
            directive: OrdersDirective::PlaceBeacon {
                at: GroundPoint {
                    x: base.x + Num::int(x),
                    z: base.z + Num::int(z),
                },
            }
            .into(),
        });
        play.order(&places);
        play.step();
        play.step();
        let placed = play.owned(BEACON, 0)?;
        let world = play.game();
        let units = MatchUnits::of(world);
        let team = |player_slot| {
            let mut owned = units
                .all()
                .filter(|(_, unit)| MatchUnits::owned_by(unit, player_slot));
            owned.find_map(|(_, unit)| unit.get::<Team>().copied())
        };
        let seen_by = |team: Option<Team>| {
            (placed.iter())
                .filter(|&&beacon| {
                    let seen = units
                        .unit(beacon)
                        .get::<SeenBy>()
                        .and_then(|seen| seen.get());
                    team.zip(seen)
                        .is_some_and(|(team, seen)| seen.contains(team))
                })
                .count()
        };
        let seen = [seen_by(team(0)), seen_by(team(1))];
        if !placed.is_empty() {
            play.order(&[Self::group(&placed, OrdersDirective::RemoveBeacon)]);
            play.step();
        }
        Ok([placed.len(), seen[0], seen[1], play.owned(BEACON, 0)?.len()])
    }

    /// The order of `directive` to the group `units`.
    fn group(units: &[StableId], directive: OrdersDirective) -> Order {
        Order {
            units: OrderUnits::new(units).expect("a group of units"),
            directive: directive.into(),
        }
    }

    /// Orders player 1's `unit` to fire at the ground at `target` in the tick `play` runs next,
    /// then runs ticks until a weapon of it fires twice, as its slots' times to be ready again
    /// move; the ticks of each shot from the order, the order's own among them.
    fn shots(
        play: &mut MatchPlay<'_>,
        unit: StableId,
        target: GroundPoint,
    ) -> Result<[u64; 2], CheckFailure> {
        let mut before: Vec<Tick> = play.times(unit).iter().map(|time| time.ready_at).collect();
        play.order(&[Order::one(
            unit,
            OrdersDirective::AttackGround { at: target },
        )]);
        let mut shots = [0; 2];
        let mut ticks = 0;
        for shot in &mut shots {
            *shot = ticks
                + play.step_until("a shot at the ground", |play| {
                    let times = play.times(unit).iter();
                    times.zip(&before).any(|(time, &was)| time.ready_at != was)
                })?;
            ticks = *shot;
            before = play.times(unit).iter().map(|time| time.ready_at).collect();
        }
        Ok(shots)
    }

    /// How far from `goal` on the ground `unit` stands.
    fn left(play: &MatchPlay<'_>, unit: StableId, goal: GroundPoint) -> Num {
        let at = MatchUnits::of(play.game()).position(unit);
        at.ground_offset(Vec3::new(goal.x, Num::ZERO, goal.z))
            .length()
    }

    /// The radius of the body of `unit`, which the match holds; a failure for a unit of none.
    fn radius(play: &MatchPlay<'_>, unit: StableId) -> Result<Num, CheckFailure> {
        let unit = MatchUnits::of(play.game()).unit(unit);
        let body = unit.get::<Body>().copied().and_then(Body::radius);
        body.ok_or(CheckFailure::NoStep("a Crusader's body"))
    }

    /// The formation `unit`, which the match holds, keeps a place in, if any.
    fn formation(play: &MatchPlay<'_>, unit: StableId) -> Option<FormationPlace> {
        let unit = MatchUnits::of(play.game()).unit(unit);
        unit.get::<Formation>().copied().and_then(Formation::get)
    }

    /// The step of its own `unit`, which the match holds, walks a tick at, if it walks.
    fn step_of(play: &MatchPlay<'_>, unit: StableId) -> Option<Num> {
        let unit = MatchUnits::of(play.game()).unit(unit);
        unit.get::<MoveStep>().map(|step| step.get())
    }

    /// The step of the pace `unit`, which the match holds, walks at, if any.
    fn pace(play: &MatchPlay<'_>, unit: StableId) -> Option<Num> {
        let unit = MatchUnits::of(play.game()).unit(unit);
        let paced = unit.get::<WalkPace>().copied().and_then(WalkPace::get);
        paced.map(|paced| paced.step.get())
    }

    /// The count of points after its destination of the path `unit`, which the match holds,
    /// walks, if it is on a move.
    fn path(play: &MatchPlay<'_>, unit: StableId) -> Option<usize> {
        let unit = MatchUnits::of(play.game()).unit(unit);
        let path = unit.get::<Waypoints>().and_then(Waypoints::path);
        path.map(<[Vec3]>::len)
    }

    /// The post `unit`, which the match holds, guards, if any.
    fn guard(play: &MatchPlay<'_>, unit: StableId) -> Option<GuardPost> {
        let unit = MatchUnits::of(play.game()).unit(unit);
        unit.get::<Guard>().copied().and_then(Guard::post)
    }
}

impl OrdersUnits {
    /// The units of `play`'s base starts the play orders: the first two Crusaders and Rebels and
    /// the first Humvee; a failure when a start lacks one.
    fn of(play: &MatchPlay<'_>) -> Result<Self, CheckFailure> {
        let two = |unit, player_slot| -> Result<[StableId; 2], CheckFailure> {
            match play.owned(unit, player_slot)?[..] {
                [one, two, ..] => Ok([one, two]),
                _ => Err(CheckFailure::NoStartUnit { player_slot, unit }),
            }
        };
        let humvee = play.owned(HUMVEE, 0)?.first().copied();
        Ok(Self {
            crusaders: two(CRUSADER, 0)?,
            humvee: humvee.ok_or(CheckFailure::NoStartUnit {
                player_slot: 0,
                unit: HUMVEE,
            })?,
            rebels: two(REBEL, 1)?,
        })
    }
}
