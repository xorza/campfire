use std::num::NonZeroU32;

use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_math::Num;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::StableId;
use campfire_stats::Level;
use campfire_units::GroundPoint;

use crate::failure::CheckFailure;
use crate::match_play::{BaseStarts, MatchPlay, PlayTools, PlayWalk};
use crate::pins::PilotSteps;

/// America's Humvee, which turns veteran and ejects its pilot, the Crusader the pilot enters, the
/// pilot, and the ambulance, whose two of player 2 the Humvee kills.
const HUMVEE: &str = "americavehiclehumvee";
const CRUSADER: &str = "americatankcrusader";
const PILOT: &str = "americainfantrypilot";
const AMBULANCE: &str = "americavehiclemedic";

/// The players' slots in the play's match.
const AMERICA: u32 = 0;
const OTHER: u32 = 1;

/// How far apart the ambulances stand, across the middle, and how far from them the Humvee and the
/// Crusader stand: within the Humvee's range of 150, and the Crusader's of 150 from the Humvee.
const AMBULANCES_APART: i64 = 20;
const HUMVEE_OFF: i64 = 100;
const CRUSADER_OFF: i64 = 180;

/// The pilot play on Tournament Desert (04-capabilities/actions.md, A spawn may take its maker's
/// level; 09-zero-hour.md, An ejection is a death action; 09-zero-hour.md, A pilot's entry is a
/// use): player 1 and player 2, each America from its base start, ordered nothing but the play's
/// orders. Player 2's two ambulances walk to the middle of the map, and player 1's Humvee kills
/// them, which makes it a veteran; America's Crusader then kills the Humvee, which ejects a
/// veteran pilot, and the pilot enters the Crusader, which gains its level.
#[derive(Debug)]
pub(crate) struct PilotPlay;

impl PilotPlay {
    /// Plays the pilot in a match of `packages` at `rate` ticks a second: its steps, or none, with
    /// each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<PilotSteps> {
        let played =
            BaseStarts::AMERICA_AMERICA.play(packages, rate, tools, |play, _| Self::steps(play));
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick.
    fn steps(play: &mut MatchPlay<'_>) -> Result<PilotSteps, CheckFailure> {
        play.step();
        let humvee = play.first_owned(HUMVEE, AMERICA)?;
        let crusader = play.first_owned(CRUSADER, AMERICA)?;
        let ambulances = play.owned(AMBULANCE, OTHER)?;
        let [first, second] = ambulances[..] else {
            return Err(CheckFailure::NoStartUnit {
                player_slot: OTHER,
                unit: AMBULANCE,
            });
        };
        let (one, two) = (play.start(1)?, play.start(2)?);
        let middle = GroundPoint {
            x: (one.x + two.x) / Num::int(2),
            z: (one.z + two.z) / Num::int(2),
        };
        let off = |x: i64, z: i64| GroundPoint {
            x: middle.x + Num::int(x),
            z: middle.z + Num::int(z),
        };
        play.walk(&[
            PlayWalk {
                player_slot: OTHER,
                unit: first,
                to: off(0, -AMBULANCES_APART),
            },
            PlayWalk {
                player_slot: OTHER,
                unit: second,
                to: off(0, AMBULANCES_APART),
            },
        ])?;
        play.walk(&[PlayWalk {
            player_slot: AMERICA,
            unit: humvee,
            to: off(-HUMVEE_OFF, 0),
        }])?;
        for ambulance in [first, second] {
            if !play.dead(ambulance) {
                let attack = OrdersDirective::Attack { target: ambulance };
                play.order_as(AMERICA, &[Order::one(humvee, attack)]);
                play.step_until("an ambulance's death", |play| play.dead(ambulance))?;
            }
        }
        let humvee_level = Self::level(play, humvee);
        play.walk(&[PlayWalk {
            player_slot: AMERICA,
            unit: crusader,
            to: off(-CRUSADER_OFF, 0),
        }])?;
        let attack = OrdersDirective::ForceAttack { target: humvee };
        play.order_as(AMERICA, &[Order::one(crusader, attack)]);
        play.step_until("the Humvee's death", |play| play.dead(humvee))?;
        play.step_until("the pilot's ejection", |play| {
            play.owned(PILOT, AMERICA)
                .is_ok_and(|pilots| !pilots.is_empty())
        })?;
        let pilot = play.first_owned(PILOT, AMERICA)?;
        let pilot_level = Self::level(play, pilot);
        let enter = OrdersDirective::Use { target: crusader };
        play.order_as(AMERICA, &[Order::one(pilot, enter)]);
        play.step_until("the pilot's entry", |play| play.dead(pilot))?;
        Ok(PilotSteps {
            humvee_level,
            pilot_level,
            crusader_level: Self::level(play, crusader),
        })
    }

    /// The level of `unit`, which the match holds.
    fn level(play: &MatchPlay<'_>, unit: StableId) -> u32 {
        let units = MatchUnits::of(play.game());
        let level = units.unit(unit).get::<Level>();
        level.expect("a unit of the veterancy has a level").get()
    }
}
