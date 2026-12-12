use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_capabilities::Order;
use campfire_math::Num;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_units::GroundPoint;

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools, PlayWalk};
use crate::pins::HijackSteps;

/// America's Crusader, and the stealth general's Hijacker who takes it.
const CRUSADER: &str = "americatankcrusader";
const HIJACKER: &str = "slth_glainfantryhijacker";
const HIJACK: &str = "hijack_slth_glainfantryhijacker";

/// The players' slots in the play's match.
const AMERICA: u32 = 0;
const GLA: u32 = 1;

/// How far from the Crusader the Hijacker stands as it is ordered, across its path, which the
/// Crusader would crush it on.
const APART: i64 = 30;

/// The hijack play on Tournament Desert (09-zero-hour.md, A hijack captures and spends its unit):
/// player 1, America, and player 2, GLA's stealth general, each from its base start, ordered
/// nothing but the play's orders. America's Crusader walks to the middle of the map and the
/// Hijacker near it; ordered to hijack it, the Hijacker takes the Crusader for GLA and is gone.
#[derive(Debug)]
pub(crate) struct HijackPlay;

impl HijackPlay {
    /// Plays the hijack in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<HijackSteps> {
        let hijack = match_play::slot(&packages, HIJACKER, HIJACK)
            .map_err(|failure| failures.push(failure))
            .ok()?;
        let played = BaseStarts::AMERICA_STEALTH_GLA
            .play(packages, rate, tools, |play, _| Self::steps(play, hijack));
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick, the hijack in its slot `hijack`.
    fn steps(play: &mut MatchPlay<'_>, hijack: u8) -> Result<HijackSteps, CheckFailure> {
        play.step();
        let crusader = play.first_owned(CRUSADER, AMERICA)?;
        let hijacker = play.first_owned(HIJACKER, GLA)?;
        let (one, two) = (play.start(1)?, play.start(2)?);
        let middle = GroundPoint {
            x: (one.x + two.x) / Num::int(2),
            z: (one.z + two.z) / Num::int(2),
        };
        let near = GroundPoint {
            x: middle.x + Num::int(APART),
            z: middle.z,
        };
        play.walk(&[
            PlayWalk {
                player_slot: AMERICA,
                unit: crusader,
                to: middle,
            },
            PlayWalk {
                player_slot: GLA,
                unit: hijacker,
                to: near,
            },
        ])?;
        let order = OrdersDirective::Slot {
            slot: hijack,
            target: ActionTarget::Unit(crusader),
        };
        play.order_as(GLA, &[Order::one(hijacker, order)]);
        let taken = play.run_until(|play| play.owner(crusader) == Some(GLA));
        Ok(HijackSteps {
            hijacked: taken.is_some(),
            spent: play.dead(hijacker),
        })
    }
}
