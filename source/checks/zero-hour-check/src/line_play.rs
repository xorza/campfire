use std::cell::Cell;
use std::num::NonZeroU32;

use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_math::{Num, Vec3};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::{Position, SimWorld, StableId};
use campfire_units::{Body, GroundPoint, MapBook, MatchGround};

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
        let played =
            BaseStarts::AMERICA_GLA.play(packages, rate, tools, |play, _| Self::steps(play));
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick.
    fn steps(play: &mut MatchPlay<'_>) -> Result<LineSteps, CheckFailure> {
        play.step();
        let crusader = play.first_owned(CRUSADER, AMERICA)?;
        let worker = play.first_owned(WORKER, GLA)?;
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
        let standing = |play: &MatchPlay<'_>, unit| {
            Standing::of(play, unit).expect("the line play's units stand until it strikes")
        };
        let stood = standing(play, crusader);
        let blocked = !Standing::clear([stood, standing(play, worker)], play);
        let full = play.life(worker);
        let attack = [Order::one(
            crusader,
            OrdersDirective::Attack { target: worker },
        )];
        play.order_as(AMERICA, &attack);
        // The strike may kill the worker, which then is gone: its stand is its last.
        let last = Cell::new(standing(play, worker));
        let struck = (play.run_until(|play| {
            if let Some(stands) = Standing::of(play, worker) {
                last.set(stands);
            }
            play.life(worker) != full
        }))
        .is_some();
        let fired = standing(play, crusader);
        let target = last.get();
        let nearer = (stood.ground() - target.ground()).length()
            - (fired.ground() - target.ground()).length();
        let walked = nearer > Num::int(WALKED);
        let clear = Standing::clear([fired, target], play);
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
        let ground = play.game().resource::<MatchGround>();
        let line = |from, to, slack| Self::clears(ground, bodies, [from, to], slack);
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

    /// Whether the line from the top of a unit of the body `bodies[0]` at `places[0]` to the
    /// center of one of `bodies[1]` at `places[1]` clears the match's `ground` by `slack`, as an
    /// action's reach tests it.
    fn clears(
        ground: &MatchGround,
        bodies: [Option<&Body>; 2],
        places: [Vec3; 2],
        slack: Num,
    ) -> bool {
        let [from, to] = [0, 1].map(|end| Body::volume(bodies[end], places[end], ground));
        ground.clear_line(from.top(), to.center(), slack)
    }
}

/// Where a unit stands, and its body, none for a unit of none.
#[derive(Debug, Clone, Copy)]
struct Standing {
    place: Vec3,
    body: Option<Body>,
}

impl Standing {
    /// Where `unit` stands, none once it is gone from the match.
    fn of(play: &MatchPlay<'_>, unit: StableId) -> Option<Self> {
        let entity = play.game().entity_of(unit)?;
        let unit = play.game().entity(entity);
        Some(Self {
            place: unit.get::<Position>().expect("a unit's place").get(),
            body: unit.get::<Body>().copied(),
        })
    }

    /// Its place on the ground plane.
    const fn ground(self) -> Vec3 {
        Vec3::new(self.place.x, Num::ZERO, self.place.z)
    }

    /// Whether the line from the top of `stands[0]` to the center of `stands[1]` clears the
    /// match's ground by `SLACK`.
    fn clear(stands: [Self; 2], play: &MatchPlay<'_>) -> bool {
        let ground = play.game().resource::<MatchGround>();
        let bodies = stands.map(|stand| stand.body);
        LinePlay::clears(
            ground,
            [bodies[0].as_ref(), bodies[1].as_ref()],
            stands.map(|stand| stand.place),
            SLACK,
        )
    }
}
