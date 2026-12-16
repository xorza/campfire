use std::cell::Cell;
use std::num::NonZeroU32;

use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_math::{Num, Vec3};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::{SimWorld, StableId};
use campfire_units::{GroundPoint, HeightGrid, LoweredSamples, MatchGround};

use crate::failure::CheckFailure;
use crate::match_play::{
    BaseStarts, BuildingDozer, MatchPlay, PlannedBuilding, PlayTools, PlayWalk,
};
use crate::pins::{GapDrive, PathSteps};

/// China's player slot in the play's match.
const CHINA: u32 = 0;

/// China's dozer, the power plants it builds a gap apart, and the war factory it builds on a
/// slope.
const DOZER: &str = "chinavehicledozer";
const PLANT: &str = "chinapowerplant";
const BUILD_PLANT: &str = "build_chinapowerplant";
const FACTORY: &str = "chinawarfactory";
const BUILD_FACTORY: &str = "build_chinawarfactory";

/// The tanks that drive at the gap: the Battlemaster, of a bounding circle 31.6 m across, whose
/// room is three cells wide, and the Overlord, 58.1 m across, whose room is five wide, as
/// `getRadiusAndCenter` draws them.
const BATTLEMASTER: &str = "chinatankbattlemaster";
const OVERLORD: &str = "chinatankoverlord";

/// The power plants, boxes 54 m wide along `x` and 68 deep along `z`, north-west of China's start
/// at (1005, −584), clear of its base's units: their sides at `x = 698` and `732`, each 2 m past
/// a line of the pathing grid's cells of 10 m from the bounds' corner at (−350, −3040), so the
/// cells from 700 to 730, three whole cells, stand open between them, from `z = −334` to `−266`.
const PLANTS: [PlannedBuilding; 2] = [
    PlannedBuilding {
        unit: PLANT,
        action: BUILD_PLANT,
        at: [671, -300, 0],
    },
    PlannedBuilding {
        unit: PLANT,
        action: BUILD_PLANT,
        at: [759, -300, 0],
    },
];

/// The gap between the plants, `[x, z]` from and to.
const GAP: [[i64; 2]; 2] = [[698, -334], [732, -266]];

/// Where a tank waits south of the gap, and where it drives to north of it, on the line of the
/// middle cell's center.
const SOUTH: [i64; 2] = [715, -420];
const NORTH: [i64; 2] = [715, -180];

/// Where the dozer goes once it built the plants, and a tank once it drove past them, so neither
/// stands in the next one's way: east of the plants, and east of the gap's goal.
const DOZER_ASIDE: [i64; 2] = [880, -440];
const TANK_ASIDE: [i64; 2] = [880, -150];

/// The war factory's box, 114 m wide along `x` and 122 deep along `z`, half each.
const FACTORY_HALF: [i64; 2] = [57, 61];

/// The points the play tries for the war factory, west to east along `z = −950`, on the rise
/// south of China's base, `FACTORY_STEP_M` apart; and where its dozer walks first, north of the
/// point, so its team sees where it builds.
const FACTORY_XS: [i64; 2] = [700, 1000];
const FACTORY_STEP_M: usize = 20;
const FACTORY_Z: i64 = -950;
const FACTORY_LOOK_M: i64 = 120;

/// The pathfinder's play on Tournament Desert (04-capabilities/navigation.md, A walker's room may
/// be whole cells; 04-capabilities/00-overview.md, A building flattens the ground under it): player
/// 1, China, and player 2, America, each from its base start, ordered nothing but the play's
/// orders. China's dozer builds the war factory at the first point of `FACTORY_XS` whose ground
/// under its box rises at least two steps, which its site flattens, then two power plants three
/// cells apart; its Battlemaster drives from south of the gap to north of it and passes through it,
/// and its Overlord, too wide for it, drives round the plants.
#[derive(Debug)]
pub(crate) struct PathPlay;

impl PathPlay {
    /// Plays the pathfinder in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<PathSteps> {
        let played = BaseStarts::CHINA_AMERICA.play(packages, rate, tools, Self::steps);
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, of `packages`, from its start's tick.
    fn steps(play: &mut MatchPlay<'_>, packages: &ModePackages) -> Result<PathSteps, CheckFailure> {
        play.step();
        let dozer = BuildingDozer {
            unit: DOZER,
            id: play.first_owned(DOZER, CHINA)?,
        };
        let sloped = |at: [i64; 2]| {
            let [low, high] = Self::under(Self::grid(play), at);
            high - low >= 2
        };
        let [from, to] = FACTORY_XS;
        let factory = ((from..=to).step_by(FACTORY_STEP_M))
            .map(|x| [x, FACTORY_Z])
            .find(|&at| sloped(at))
            .ok_or(CheckFailure::NoSlope)?;
        let building = PlannedBuilding {
            unit: FACTORY,
            action: BUILD_FACTORY,
            at: [factory[0], factory[1], 0],
        };
        let before = Self::under(Self::grid(play), factory);
        Self::walk(play, dozer.id, [factory[0], factory[1] + FACTORY_LOOK_M])?;
        let held = play.owned(FACTORY, CHINA)?.len();
        play.build_of(packages, dozer, building, held + 1)?;
        let lowered = Self::lowered(play);
        let after = Self::under(Self::grid(play), factory);
        let held = play.owned(PLANT, CHINA)?.len();
        for (at, &plant) in PLANTS.iter().enumerate() {
            play.build_of(packages, dozer, plant, held + at + 1)?;
        }
        Self::walk(play, dozer.id, DOZER_ASIDE)?;
        let battlemaster = play.first_owned(BATTLEMASTER, CHINA)?;
        let overlord = play.first_owned(OVERLORD, CHINA)?;
        let battlemaster = Self::drive(play, battlemaster)?;
        let overlord = Self::drive(play, overlord)?;
        Ok(PathSteps {
            factory_x: factory[0],
            lowered,
            before,
            after,
            battlemaster,
            overlord,
        })
    }

    /// The ground's height grid as it stands.
    fn grid<'a>(play: &'a MatchPlay<'_>) -> &'a HeightGrid {
        play.game()
            .resource::<MatchGround>()
            .grid()
            .expect("Tournament Desert has a height grid")
    }

    /// The lowest and the highest of the samples of `grid` under the war factory's box at
    /// `[x, z]`, unturned, its edge among them.
    fn under(grid: &HeightGrid, [x, z]: [i64; 2]) -> [u8; 2] {
        let [origin_x, origin_z] = grid.origin();
        let cell = grid.cell();
        let columns = grid.columns();
        let mut under = [u8::MAX, u8::MIN];
        for (index, &height) in grid.samples().iter().enumerate() {
            let index = u32::try_from(index).expect("a grid's sample count fits its index");
            let at_x = origin_x + cell * Num::int((index % columns).into());
            let at_z = origin_z + cell * Num::int((index / columns).into());
            let off = [at_x - Num::int(x), at_z - Num::int(z)];
            if off[0].abs() <= Num::int(FACTORY_HALF[0])
                && off[1].abs() <= Num::int(FACTORY_HALF[1])
            {
                under = [under[0].min(height), under[1].max(height)];
            }
        }
        assert!(under[0] <= under[1], "a war factory stands over samples");
        under
    }

    /// How many samples of the map the match lowered.
    fn lowered(play: &MatchPlay<'_>) -> usize {
        let game = play.game();
        let entity = game
            .entity_of(StableId::MATCH)
            .expect("a match that started has its entity");
        game.get::<LoweredSamples>(entity)
            .expect("the match's entity holds its lowered samples")
            .iter()
            .count()
    }

    /// Walks `unit` of China to `[x, z]`, until it stands with no destination.
    fn walk(
        play: &mut MatchPlay<'_>,
        unit: StableId,
        [x, z]: [i64; 2],
    ) -> Result<(), CheckFailure> {
        let to = GroundPoint {
            x: Num::int(x),
            z: Num::int(z),
        };
        play.walk(&[PlayWalk {
            player_slot: CHINA,
            unit,
            to,
        }])
    }

    /// Drives `tank` south of the gap, then north past it, then aside: whether it stood in the
    /// gap on the way, and how far it stopped from its goal north of it, in whole meters.
    fn drive(play: &mut MatchPlay<'_>, tank: StableId) -> Result<GapDrive, CheckFailure> {
        Self::walk(play, tank, SOUTH)?;
        let [[x0, z0], [x1, z1]] = GAP.map(|corner| corner.map(Num::int));
        let in_gap = |at: Vec3| (x0..=x1).contains(&at.x) && (z0..=z1).contains(&at.z);
        let through = Cell::new(false);
        let [x, z] = NORTH.map(Num::int);
        let north = OrdersDirective::Move {
            to: GroundPoint { x, z },
        };
        play.order_as(CHINA, &[Order::one(tank, north)]);
        play.step_until("a drive past the gap", |play| {
            through.set(through.get() || in_gap(MatchUnits::of(play.game()).position(tank)));
            play.destination(tank).is_none()
        })?;
        let at = MatchUnits::of(play.game()).position(tank);
        let off = (at - Vec3::new(x, Num::ZERO, z)).ground().length();
        Self::walk(play, tank, TANK_ASIDE)?;
        Ok(GapDrive {
            through: through.get(),
            off_m: off.floor(),
        })
    }
}
