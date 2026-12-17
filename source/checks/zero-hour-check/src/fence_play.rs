use std::num::NonZeroU32;

use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_math::{Num, Vec3};
use campfire_navigation::Toppled;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::{SimWorld, StableId};
use campfire_units::{Facing, GroundPoint, Units};
use campfire_values::UnitType;

use crate::failure::CheckFailure;
use crate::match_play::{BaseStarts, MatchPlay, PlayTools, STEP_LIMIT};
use crate::pins::FenceSteps;

/// America's tank that crushes, a crusher of 2, and the chain-link fence it fells.
const CRUSADER: &str = "americatankcrusader";
const FENCE: &str = "chainlinkfence01";

/// America's slot in the play's match.
const AMERICA: u32 = 0;

/// Where the fence the play crosses stands: Tournament Urban's one chain-link fence in the open,
/// as each of its rows stands along ground its map walls off.
const LONE_FENCE: [i16; 2] = [2519, -1923];

/// How far from the fence's line the Crusader stands before it crosses it and after: past its
/// body's 18 and the line's 1 to each side, so it stands clear of the fence on either side.
const OFF_LINE: i64 = 60;

/// The fence play on Tournament Urban (04-capabilities/navigation.md, A trampler is a crusher;
/// 04-capabilities/navigation.md, A topple of a body starts at its touch;
/// 04-capabilities/navigation.md, A topple may fall to its sides; 09-zero-hour.md, A fence is
/// trampled; 09-zero-hour.md, `ToppleUpdate` fells for a crusher above 1): player 1, America, and
/// player 2, GLA, each from its base start, ordered nothing but the play's orders. America's
/// Crusader drives to a point beside the middle of the map's lone chain-link fence, then across the
/// fence's line to the point as far on its other side, and fells the fence, which falls to one of
/// its sides.
#[derive(Debug)]
pub(crate) struct FencePlay;

/// The fence the play crosses: its unit, the middle of its line, and the way it faces, along its
/// line.
#[derive(Debug, Clone, Copy)]
struct Fence {
    unit: StableId,
    middle: Vec3,
    facing: Facing,
}

impl FencePlay {
    /// Plays the fence in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<FenceSteps> {
        let played =
            BaseStarts::AMERICA_GLA.play(packages, rate, tools, |play, _| Self::steps(play));
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick.
    fn steps(play: &mut MatchPlay<'_>) -> Result<FenceSteps, CheckFailure> {
        play.step();
        let crusader = play.first_owned(CRUSADER, AMERICA)?;
        let fence = Self::lone_fence(play)?;
        // The way across the fence's line, from the Crusader's side to the other.
        let [x, z] = Facing::of(fence.facing.degrees() + Num::int(90)).way();
        let across = Vec3::new(x, Num::ZERO, z);
        let from = MatchUnits::of(play.game()).position(crusader);
        let side = if (from - fence.middle).ground().dot(across) > Num::ZERO {
            -Num::ONE
        } else {
            Num::ONE
        };
        let off = across * (side * Num::int(OFF_LINE));
        let before = Self::drive(play, crusader, fence.middle - off, fence.unit)?;
        let felled = Self::drive(play, crusader, fence.middle + off, fence.unit)?;
        let at = MatchUnits::of(play.game()).position(crusader);
        Ok(FenceSteps {
            standing: before.is_none(),
            felled: felled.is_some(),
            sideways: felled.is_some_and(|felled| felled.away.apart(fence.facing) == Num::int(90)),
            crossed: at.within_ground(fence.middle + off, Num::ONE),
        })
    }

    /// The chain-link fence nearest `LONE_FENCE`; a failure when the map holds none.
    fn lone_fence(play: &MatchPlay<'_>) -> Result<Fence, CheckFailure> {
        let world = play.game();
        let fence_type: UnitType =
            Units::type_named(world, FENCE).ok_or(CheckFailure::NoType(FENCE))?;
        let units = MatchUnits::of(world);
        let from = Vec3::from((LONE_FENCE[0], 0, LONE_FENCE[1]));
        let fences = units
            .all()
            .filter(|(_, unit)| unit.get::<UnitType>() == Some(&fence_type));
        let off = |&(id, _): &(StableId, _)| (units.position(id) - from).ground().length();
        let (unit, entity) = fences
            .min_by_key(off)
            .ok_or(CheckFailure::NoStep("a chain-link fence on the map"))?;
        Ok(Fence {
            unit,
            middle: units.position(unit),
            facing: entity
                .get::<Facing>()
                .copied()
                .unwrap_or(Facing::of(Num::ZERO)),
        })
    }

    /// Orders the Crusader onto `to`, then runs ticks until it stands with no destination, at
    /// most `STEP_LIMIT`; how `fence` fell on the way, if it did, read as it falls, since it goes
    /// once it has lain its time.
    fn drive(
        play: &mut MatchPlay<'_>,
        crusader: StableId,
        to: Vec3,
        fence: StableId,
    ) -> Result<Option<Toppled>, CheckFailure> {
        let to = GroundPoint { x: to.x, z: to.z };
        let order = [Order::one(crusader, OrdersDirective::Move { to })];
        play.order_as(AMERICA, &order);
        play.step_until("the Crusader's start", |play| {
            play.destination(crusader).is_some()
        })?;
        let mut felled = None;
        for _ in 0..STEP_LIMIT {
            play.step();
            let world = play.game();
            felled = felled.or_else(|| world.get::<Toppled>(world.entity_of(fence)?).copied());
            if play.destination(crusader).is_none() {
                return Ok(felled);
            }
        }
        Err(CheckFailure::NoStep("the Crusader's drive"))
    }
}
