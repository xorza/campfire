use std::cell::Cell;
use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_capabilities::Order;
use campfire_common::Tick;
use campfire_harness::MatchUnits;
use campfire_math::{Num, Vec3};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_production::Repairer;
use campfire_sim::StableId;
use campfire_units::{GroundPoint, Life, Tethered};

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools, PlayWalk};
use crate::pins::{DroneSteps, DroneTicks};

/// America's Crusaders, the Battle drone the first buys, its research, and player 2's Ranger,
/// which the Crusader and its drone kill, and Missile Defender, which shoots the drone down.
const CRUSADER: &str = "americatankcrusader";
const DRONE: &str = "americavehiclebattledrone";
const RESEARCH: &str = "research_upgrade_americabattledrone";
const RANGER: &str = "americainfantryranger";
const DEFENDER: &str = "americainfantrymissiledefender";

/// The players' slots in the play's match.
const AMERICA: u32 = 0;
const OTHER: u32 = 1;

/// How far from the middle the other Crusader stands, within its range of 150 of the first, and
/// the Ranger and then the Missile Defender, past the reach of the first and its drone, which scan
/// for no target walking, and the Missile Defender's own of 175.
const SHOOTER_OFF: i64 = 120;
const RANGER_OFF: i64 = 250;

/// How far from the middle the Missile Defender walks once the drone falls, so far past its
/// range that it fires at nothing more, as its missiles, curving by their thrust, would strike
/// the next drone on their way to the Crusader.
const DEFENDER_AWAY: i64 = 2 * RANGER_OFF;

/// How far from its vehicle on the ground a guarding drone stays: its guard's 35 and the 15 it
/// settles within.
const GUARDED: i64 = 35 + 15;

/// The drone play on Tournament Desert (09-zero-hour.md, A drone is its upgrade's spawn;
/// 04-capabilities/production.md, A tied unit may follow its maker; 04-capabilities/production.md,
/// A follower mends its maker; 09-zero-hour.md, A drone's death frees its upgrade;
/// 04-capabilities/actions.md, A tie may die with its maker): player 1 and player 2, each America
/// from its base start, ordered nothing but the play's orders. Player 1's Crusader buys its Battle
/// drone and drives to the middle of the map, the drone following; its other Crusader's shells hurt
/// it below 60 %, and the drone welds it whole. Player 2's Ranger then walks up, and the Crusader
/// attacks it, the drone firing beside it; the Crusader drives back, and player 2's Missile
/// Defender walks where the Ranger stood, sees the drone and shoots it down, which frees the
/// Crusader to buy another, and walks away; the other Crusader then kills the first, and its new drone falls with
/// it.
#[derive(Debug)]
pub(crate) struct DronePlay;

impl DronePlay {
    /// Plays the drone in a match of `packages` at `rate` ticks a second: its steps, or none, with
    /// each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<DroneSteps> {
        let played = match_play::slot(&packages, CRUSADER, RESEARCH).and_then(|research| {
            BaseStarts::AMERICA_AMERICA
                .play(packages, rate, tools, |play, _| Self::steps(play, research))
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick, the drone's research of the Crusader's
    /// slot `research`.
    fn steps(play: &mut MatchPlay<'_>, research: u8) -> Result<DroneSteps, CheckFailure> {
        play.step();
        let [crusader, shooter, ..] = play.owned(CRUSADER, AMERICA)?[..] else {
            return Err(CheckFailure::NoStartUnit {
                player_slot: AMERICA,
                unit: CRUSADER,
            });
        };
        let ranger = play.first_owned(RANGER, OTHER)?;
        let defender = play.first_owned(DEFENDER, OTHER)?;
        let buy = OrdersDirective::Slot {
            slot: research,
            target: ActionTarget::None,
        };
        let launched = play.until(crusader, buy, |play| {
            Ok(Self::drone_of(play, crusader)?.is_some())
        })?;
        let drone = Self::drone_of(play, crusader)?.expect("the drone launched");

        let (one, two) = (play.start(1)?, play.start(2)?);
        let middle = GroundPoint {
            x: (one.x + two.x) / Num::int(2),
            z: (one.z + two.z) / Num::int(2),
        };
        let off = |x: i64| GroundPoint {
            x: middle.x + Num::int(x),
            z: middle.z,
        };
        play.walk(&[
            PlayWalk {
                player_slot: AMERICA,
                unit: crusader,
                to: middle,
            },
            PlayWalk {
                player_slot: AMERICA,
                unit: shooter,
                to: off(-SHOOTER_OFF),
            },
        ])?;
        let followed = play.step_until("the drone's guard", |play| {
            Self::apart(play, drone, crusader) <= Num::int(GUARDED * GUARDED)
        })?;

        let fire = OrdersDirective::ForceAttack { target: crusader };
        play.order_as(AMERICA, &[Order::one(shooter, fire)]);
        play.step_until("the Crusader's wounds", |play| {
            play.life_of(crusader).is_some_and(Self::below_mend)
        })?;
        play.order_as(AMERICA, &[Order::one(shooter, OrdersDirective::Stop)]);
        let welded = Cell::new(false);
        let mended = play.step_until("the drone's weld", |play| {
            let units = MatchUnits::of(play.game());
            let order = units
                .unit(drone)
                .get::<Repairer>()
                .and_then(|repairer| repairer.order());
            welded.set(welded.get() || order.is_some_and(|order| order.target == crusader));
            play.life_of(crusader).is_some_and(Life::is_whole)
        })?;

        play.walk(&[PlayWalk {
            player_slot: OTHER,
            unit: ranger,
            to: off(RANGER_OFF),
        }])?;
        let attack = OrdersDirective::Attack { target: ranger };
        play.order_as(AMERICA, &[Order::one(crusader, attack)]);
        let ready: Vec<Tick> = play.times(drone).iter().map(|time| time.ready_at).collect();
        let fired = Cell::new(false);
        let fought = play.step_until("the Ranger's death", |play| {
            let times = play.times(drone).iter();
            fired.set(fired.get() || times.zip(&ready).any(|(time, &was)| time.ready_at != was));
            play.dead(ranger)
        })?;

        play.walk(&[PlayWalk {
            player_slot: AMERICA,
            unit: crusader,
            to: middle,
        }])?;
        play.walk(&[PlayWalk {
            player_slot: OTHER,
            unit: defender,
            to: off(RANGER_OFF),
        }])?;
        let down = OrdersDirective::Attack { target: drone };
        play.order_as(OTHER, &[Order::one(defender, down)]);
        let downed = play.step_until("the drone's fall", |play| play.dead(drone))?;
        let away = OrdersDirective::Move {
            to: off(DEFENDER_AWAY),
        };
        play.order_as(OTHER, &[Order::one(defender, away)]);

        let relaunched = play.until(crusader, buy, |play| {
            Ok(Self::drone_of(play, crusader)?.is_some_and(|again| again != drone))
        })?;
        let again = Self::drone_of(play, crusader)?.expect("the drone launched again");
        play.order_as(AMERICA, &[Order::one(shooter, fire)]);
        play.step_until("the Crusader's death", |play| play.dead(crusader))?;
        let fell = if play.dead(again) {
            0
        } else {
            play.step_until("the drone's fall with its Crusader", |play| {
                play.dead(again)
            })?
        };
        Ok(DroneSteps {
            ticks: DroneTicks {
                launched,
                followed,
                mended,
                fought,
                downed,
            },
            welded: welded.get(),
            fired: fired.get(),
            relaunched,
            fell,
        })
    }

    /// The living Battle drone of player 1 tied to `maker`, if any; a failure when the mode has no
    /// Battle drone.
    fn drone_of(play: &MatchPlay<'_>, maker: StableId) -> Result<Option<StableId>, CheckFailure> {
        let units = MatchUnits::of(play.game());
        let drones = play.owned(DRONE, AMERICA)?;
        Ok(drones.into_iter().find(|&drone| {
            let tied = units.unit(drone).get::<Tethered>();
            tied.is_some_and(|tied| tied.maker() == maker)
        }))
    }

    /// The square of the distance between `one` and `two` on the ground.
    fn apart(play: &MatchPlay<'_>, one: StableId, two: StableId) -> Num {
        let units = MatchUnits::of(play.game());
        let [one, two]: [Vec3; 2] = [one, two].map(|unit| units.position(unit));
        let [x, z] = [one.x - two.x, one.z - two.z];
        x * x + z * z
    }

    /// Whether a unit of `life` stands at or below 60 % of its most, where the Battle drone welds
    /// it first.
    fn below_mend(life: Life) -> bool {
        life.current() * Num::int(100) <= life.max() * Num::int(60)
    }
}
