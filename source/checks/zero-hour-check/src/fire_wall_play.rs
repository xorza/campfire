use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_math::{Num, Vec3};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::StableId;
use campfire_units::{GroundPoint, Units};
use campfire_values::UnitType;

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools, PlayWalk};
use crate::pins::FireWallSteps;

/// China's Dragon Tank, its fire wall's button and the segment its flames leave.
const DRAGON: &str = "chinatankdragon";
const FIRE_WALL: &str = "fire_secondary_chinatankdragon";
const SEGMENT: &str = "firewallsegment";

/// The player slot that lays the fire wall.
const CHINA: u32 = 0;

/// How far from China's start toward America's the Dragon Tank walks before it is ordered: open
/// ground past its base.
const OUT_M: i64 = 300;
/// How far from the Dragon Tank toward America's start each fire wall is aimed: within its
/// weapon's range of 25 past its body's 18, then past it.
const NEAR_M: i64 = 20;
const FAR_M: i64 = 60;
/// How long after its first segment the play measures the wall the Dragon Tank's sweep lays.
const WALL_TICKS: u32 = 30;

/// The fire wall play on Tournament Desert (09-zero-hour.md, A fire at a point is an attack its
/// button orders): player 1, China, and player 2, America, each from its base start, ordered
/// nothing but the play's orders. China's Dragon Tank walks out of its base and lays its fire wall
/// at a point within its weapon's range, where its flames, from a nozzle 13 m up at its turret's
/// least pitch, land past the point, along an arc its turret's sweep swings 60° either side of the
/// point (04-capabilities/combat.md, A turret may sweep as it fires); then, stopped and its
/// segments gone, at one past its range,
/// which it walks into range of. Its segments, of no collision, walk of no body, so they ask a
/// route each as they wander and steer round nothing (09-zero-hour.md, An object of no collision
/// walks of no body).
#[derive(Debug)]
pub(crate) struct FireWallPlay;

impl FireWallPlay {
    /// Plays the fire wall in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<FireWallSteps> {
        let slot = match_play::slot(&packages, DRAGON, FIRE_WALL);
        let played = slot.and_then(|slot| {
            BaseStarts::CHINA_AMERICA.play(packages, rate, tools, |play, _| Self::steps(play, slot))
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick, the fire wall in the Dragon Tank's slot
    /// `slot`.
    fn steps(play: &mut MatchPlay<'_>, slot: u8) -> Result<FireWallSteps, CheckFailure> {
        play.step();
        let (one, two) = (play.start(1)?, play.start(2)?);
        let out = one.step_toward(two, Num::int(OUT_M));
        let out = GroundPoint { x: out.x, z: out.z };
        let dragon = play.nearest_owned(DRAGON, CHINA, out)?;
        play.walk(&[PlayWalk {
            player_slot: CHINA,
            unit: dragon,
            to: out,
        }])?;
        let from = MatchUnits::of(play.game()).position(dragon);
        let near = Self::lay(play, dragon, slot, NEAR_M)?;
        let landed = Self::segments(play)
            .map(|at| at.ground_offset(from).length())
            .min()
            .expect("a segment came");
        for _ in 0..WALL_TICKS {
            play.step();
        }
        let segments: Vec<Vec3> = Self::segments(play).collect();
        let wide = segments
            .iter()
            .flat_map(|one| segments.iter().map(|two| one.ground_offset(*two).length()))
            .max()
            .expect("a segment stands");
        play.order(&[Order::one(dragon, OrdersDirective::Stop)]);
        play.step_until("the segments' end", |play| {
            Self::segments(play).next().is_none()
        })?;
        let far = Self::lay(play, dragon, slot, FAR_M)?;
        let walked = MatchUnits::of(play.game())
            .position(dragon)
            .ground_offset(from)
            .length();
        Ok(FireWallSteps {
            near,
            landed,
            wide,
            far,
            walked,
        })
    }

    /// Orders `dragon` to lay its fire wall in `slot` at a point `apart_m` from it toward
    /// America's start, and runs the match until a segment stands: the ticks it took.
    fn lay(
        play: &mut MatchPlay<'_>,
        dragon: StableId,
        slot: u8,
        apart_m: i64,
    ) -> Result<u64, CheckFailure> {
        let from = MatchUnits::of(play.game()).position(dragon);
        let at = from.step_toward(play.start(2)?, Num::int(apart_m));
        let lay = OrdersDirective::Slot {
            slot,
            target: ActionTarget::Point(at),
        };
        play.order(&[Order::one(dragon, lay)]);
        play.step_until("a fire wall segment", |play| {
            Self::segments(play).next().is_some()
        })
    }

    /// The places of the fire wall segments that stand in `play`.
    fn segments<'a>(play: &'a MatchPlay<'_>) -> impl Iterator<Item = Vec3> + 'a {
        let world = play.game();
        let segment = Units::type_named(world, SEGMENT);
        let units = MatchUnits::of(world);
        units.all().filter_map(move |(id, unit)| {
            let of = segment.is_some_and(|segment| unit.get::<UnitType>() == Some(&segment));
            of.then(|| units.position(id))
        })
    }
}
