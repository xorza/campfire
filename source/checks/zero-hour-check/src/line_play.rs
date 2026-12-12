use std::num::NonZeroU32;

use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_math::{Num, Vec3};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::{Position, StableId};
use campfire_units::{Body, GroundPoint, MapBook};

use crate::failure::CheckFailure;
use crate::match_play::{BaseStarts, MatchPlay, PlayTools, PlayWalk};
use crate::pins::LineSteps;

/// America's tank whose gun needs a clear line, and GLA's worker it fires at.
const CRUSADER: &str = "americatankcrusader";
const WORKER: &str = "glainfantryworker";

/// The players' slots in the play's match.
const AMERICA: u32 = 0;
const GLA: u32 = 1;

/// The twelve directions the search tries, each 5 long, whose multiple of `STEPS` puts the
/// Crusader 130 m from the worker, within its gun's 150.
const DIRECTIONS: [[i64; 2]; 12] = [
    [5, 0],
    [4, 3],
    [3, 4],
    [0, 5],
    [-3, 4],
    [-4, 3],
    [-5, 0],
    [-4, -3],
    [-3, -4],
    [0, -5],
    [3, -4],
    [4, -3],
];
const STEPS: i64 = 26;

/// The share of the way from the worker the Crusader's line must clear at, 52 m of the 130, so
/// a walk toward it clears before it comes near.
const CLEARS_AT: [i64; 2] = [2, 5];

/// How much nearer the worker the Crusader must fire from than it stood to have walked on, more
/// than a turn on its place moves it.
const WALKED: i64 = 10;

/// The search's grid round the middle of the map: its step, and how many steps it goes each way.
const GRID_STEP: i64 = 20;
const GRID_REACH: i64 = 30;

/// The slack of the Crusader's line, the original's `LOS_FUDGE`.
const SLACK: Num = Num::HALF;

/// How far the ground must stand above the line where the Crusader stands, so a turn or a step
/// of the Crusader at its place does not clear it.
const BLOCKED_BY: i64 = 5;

/// The line play on Tournament Desert (04-capabilities/combat.md, An attack may need a clear line;
/// 04-capabilities/combat.md, A blocked target is out of reach; 09-zero-hour.md, `ATTACK_NEEDS_LINE_OF_SIGHT`
/// needs a clear line): player 1, America, and player 2, GLA, each from its base start, ordered
/// nothing but the play's orders. The play finds, nearest the middle of the map, a place for
/// GLA's worker and one 130 m from it for America's Crusader whose line to the worker the ground
/// blocks, and one on the way between whose line it does not; each walks to its place, and the
/// Crusader, ordered to attack the worker, walks on until its line clears, and only then fires.
#[derive(Debug)]
pub(crate) struct LinePlay;

impl LinePlay {
    /// Plays the line in a match of `packages` at `rate` ticks a second: its steps, or none, with
    /// each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<LineSteps> {
        let played = BaseStarts::AMERICA_GLA.play(packages, rate, tools, Self::steps);
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick.
    fn steps(play: &mut MatchPlay<'_>) -> Result<LineSteps, CheckFailure> {
        play.step();
        let first = |play: &MatchPlay<'_>, unit, player_slot| {
            let owned = play.owned(unit, player_slot)?;
            (owned.first().copied()).ok_or(CheckFailure::NoStartUnit { player_slot, unit })
        };
        let crusader = first(play, CRUSADER, AMERICA)?;
        let worker = first(play, WORKER, GLA)?;
        let (one, two) = (play.start(1)?, play.start(2)?);
        let middle = GroundPoint {
            x: (one.x + two.x) / Num::int(2),
            z: (one.z + two.z) / Num::int(2),
        };
        let [from, to] =
            Self::ridge(play, [crusader, worker], middle).ok_or(CheckFailure::NoRidge)?;
        play.walk(&[
            PlayWalk {
                player_slot: AMERICA,
                unit: crusader,
                to: from,
            },
            PlayWalk {
                player_slot: GLA,
                unit: worker,
                to,
            },
        ])?;
        let stood = Self::position(play, crusader);
        let blocked = !Self::clear(play, crusader, worker);
        let full = play.life(worker);
        let attack = [Order::one(
            crusader,
            OrdersDirective::Attack { target: worker },
        )];
        play.order_as(AMERICA, &attack);
        let struck = play.run_until(|play| play.life(worker) != full).is_some();
        let fired = Self::position(play, crusader);
        let target = Self::position(play, worker);
        let nearer = (stood - target).length() - (fired - target).length();
        let walked = nearer > Num::int(WALKED);
        let clear = Self::clear(play, crusader, worker);
        Ok(LineSteps {
            blocked,
            walked,
            clear,
            struck,
        })
    }

    /// The places of the Crusader and the worker, nearest `middle` on the search's grid, whose
    /// line the ground blocks by `BLOCKED_BY`, and clears at `CLEARS_AT` of the way to the worker;
    /// none when the map holds none.
    fn ridge(
        play: &MatchPlay<'_>,
        [crusader, worker]: [StableId; 2],
        middle: GroundPoint,
    ) -> Option<[GroundPoint; 2]> {
        let mut spots: Vec<[i64; 2]> = (-GRID_REACH..=GRID_REACH)
            .flat_map(|x| (-GRID_REACH..=GRID_REACH).map(move |z| [x, z]))
            .collect();
        spots.sort_by_key(|&[x, z]| (x * x + z * z, x, z));
        let map = play.game().resource::<MapBook>();
        let units = MatchUnits::of(play.game());
        let [crusader, worker] = [crusader, worker].map(|id| units.unit(id).get::<Body>().copied());
        let at = |x: Num, z: Num| Vec3::new(x, Num::ZERO, z);
        let bodies = [crusader.as_ref(), worker.as_ref()];
        let line = |from, to, slack| Self::clears(map, bodies, [from, to], slack);
        let inside = |point: Vec3| map.bounds.contains(point);
        spots.into_iter().find_map(|[x, z]| {
            let to = at(
                middle.x + Num::int(x * GRID_STEP),
                middle.z + Num::int(z * GRID_STEP),
            );
            DIRECTIONS.iter().find_map(|&[dx, dz]| {
                let [dx, dz] = [dx * STEPS, dz * STEPS].map(Num::int);
                let from = at(to.x + dx, to.z + dz);
                let [part, whole] = CLEARS_AT.map(Num::int);
                let between = at(to.x + dx * part / whole, to.z + dz * part / whole);
                let found = inside(from)
                    && inside(to)
                    && !line(from, to, Num::int(BLOCKED_BY))
                    && line(between, to, SLACK);
                found.then(|| {
                    [from, to].map(|point| GroundPoint {
                        x: point.x,
                        z: point.z,
                    })
                })
            })
        })
    }

    /// Where `unit` stands on the ground plane.
    fn position(play: &MatchPlay<'_>, unit: StableId) -> Vec3 {
        let units = MatchUnits::of(play.game());
        let position = units.unit(unit).get::<Position>().expect("a unit's place");
        let position = position.get();
        Vec3::new(position.x, Num::ZERO, position.z)
    }

    /// Whether the line from `attacker`'s top to `target`'s center clears the ground by `SLACK`
    /// where they stand.
    fn clear(play: &MatchPlay<'_>, attacker: StableId, target: StableId) -> bool {
        let map = play.game().resource::<MapBook>();
        let units = MatchUnits::of(play.game());
        let [attacker, target] = [attacker, target].map(|id| units.unit(id));
        let bodies = [attacker, target].map(|unit| unit.get::<Body>());
        let places =
            [attacker, target].map(|unit| unit.get::<Position>().expect("a unit's place").get());
        Self::clears(map, bodies, places, SLACK)
    }

    /// Whether the line from the top of a unit of the body `bodies[0]` at `places[0]` to the
    /// center of one of `bodies[1]` at `places[1]` clears the ground of `map` by `slack`, as an
    /// action's reach tests it.
    fn clears(map: &MapBook, bodies: [Option<&Body>; 2], places: [Vec3; 2], slack: Num) -> bool {
        let [from, to] = [0, 1].map(|end| Body::volume(bodies[end], places[end], map));
        map.clear_line(from.top(), to.center(), slack)
    }
}
