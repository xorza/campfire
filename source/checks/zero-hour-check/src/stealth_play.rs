use std::num::NonZeroU32;

use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_math::Num;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::StableId;
use campfire_units::{GroundPoint, SeenBy};
use campfire_values::{Team, UnitTags};
use campfire_vision::Vision;

use crate::failure::CheckFailure;
use crate::match_play::{BaseStarts, MatchPlay, PlayTools, PlayWalk};
use crate::pins::{HZ, StealthSteps};

/// GLA's hero who hides, America's Ranger who looks for him, and its drone that detects him.
const KELL: &str = "glainfantryjarmenkell";
const RANGER: &str = "americainfantryranger";
const DRONE: &str = "americavehiclesentrydrone";

/// The players' slots in the play's match.
const AMERICA: u32 = 0;
const GLA: u32 = 1;

/// How far from Kell the Ranger stands, within its sight of 100 and its rifle's reach, and the
/// drone, within its sight of 200 and its detection of 225.
const RANGER_APART: i64 = 50;
const DRONE_APART: i64 = 100;

/// The ticks the Ranger is given to strike the hidden Kell, 3 s, many times its rifle's delay.
const STRIKE_TICKS: u64 = HZ * 3;

/// The stealth play on Tournament Desert (09-zero-hour.md, A `StealthUpdate` is a stealth; 09-zero-hour.md,
/// A `StealthDetectorUpdate` detects; 04-capabilities/control.md, A hiding unit scans as its type allows): player
/// 1, America, and player 2, GLA, each from its base start, ordered nothing but the play's orders.
/// GLA's Jarmen Kell walks to the middle of the map and America's Ranger beside him; he hides, and
/// the Ranger, ordered to attack him, does not strike; then America's Sentry Drone comes near, and
/// America sees him though he hides, and the Ranger strikes him.
#[derive(Debug)]
pub(crate) struct StealthPlay;

impl StealthPlay {
    /// Plays the stealth in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<StealthSteps> {
        let played = BaseStarts::AMERICA_GLA.play(packages, rate, tools, Self::steps);
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick.
    fn steps(play: &mut MatchPlay<'_>) -> Result<StealthSteps, CheckFailure> {
        play.step();
        let first = |play: &MatchPlay<'_>, unit, player_slot| {
            let owned = play.owned(unit, player_slot)?;
            (owned.first().copied()).ok_or(CheckFailure::NoStartUnit { player_slot, unit })
        };
        let kell = first(play, KELL, GLA)?;
        let ranger = first(play, RANGER, AMERICA)?;
        let drone = first(play, DRONE, AMERICA)?;
        let america = *MatchUnits::of(play.game())
            .unit(ranger)
            .get::<Team>()
            .expect("a unit's team");
        let (one, two) = (play.start(1)?, play.start(2)?);
        let middle = GroundPoint {
            x: (one.x + two.x) / Num::int(2),
            z: (one.z + two.z) / Num::int(2),
        };
        let off = |meters: i64| GroundPoint {
            x: middle.x,
            z: middle.z + Num::int(meters),
        };
        play.walk(&[
            PlayWalk {
                player_slot: GLA,
                unit: kell,
                to: middle,
            },
            PlayWalk {
                player_slot: AMERICA,
                unit: ranger,
                to: off(RANGER_APART),
            },
        ])?;
        play.step_until("Kell's hiding", |play| Self::hides(play, kell))?;
        let hidden = !Self::seen(play, kell, america);
        let full = play.life(kell);
        let attack = [Order::one(ranger, OrdersDirective::Attack { target: kell })];
        play.order_as(AMERICA, &attack);
        for _ in 0..STRIKE_TICKS {
            play.step();
        }
        let struck_hidden = play.life(kell) != full;
        play.walk(&[PlayWalk {
            player_slot: AMERICA,
            unit: drone,
            to: off(-DRONE_APART),
        }])?;
        let detected = Self::seen(play, kell, america) && Self::hides(play, kell);
        play.order_as(AMERICA, &attack);
        let struck = play.run_until(|play| play.life(kell) != full).is_some();
        Ok(StealthSteps {
            hidden,
            struck_hidden,
            detected,
            struck,
        })
    }

    /// Whether `unit` holds the engine tag `hiding`.
    fn hides(play: &MatchPlay<'_>, unit: StableId) -> bool {
        let units = MatchUnits::of(play.game());
        let tags = units.unit(unit).get::<UnitTags>();
        tags.is_some_and(|tags| tags.tags.contains(Vision::HIDING.tag()))
    }

    /// Whether `team` saw `unit` at the last Vision stage.
    fn seen(play: &MatchPlay<'_>, unit: StableId, team: Team) -> bool {
        let units = MatchUnits::of(play.game());
        let seen = units.unit(unit).get::<SeenBy>().and_then(|seen| seen.get());
        seen.is_some_and(|teams| teams.contains(team))
    }
}
