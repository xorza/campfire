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
/// America's strategy center, its research of Advanced Training, and the stat it raises.
const CENTER: &str = "americastrategycenter";
const TRAINING: &str = "research_upgrade_americaadvancedtraining";
const SCALE: &str = "xp_scale";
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
/// nothing but the play's orders. America's strategy center researches Advanced Training, which
/// doubles its Crusader's gains of experience; the Crusader walks to the middle of the map and the
/// Hijacker nearest it near it; ordered to hijack it, the Hijacker takes the Crusader for GLA and
/// is gone, and the Crusader keeps its training (04-capabilities/stats.md, An upgrade may stay).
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
        let slots = [(HIJACKER, HIJACK), (CENTER, TRAINING)]
            .map(|(unit, action)| match_play::slot(&packages, unit, action));
        let [Ok(hijack), Ok(training)] = slots else {
            failures.extend(slots.into_iter().filter_map(Result::err));
            return None;
        };
        let played = BaseStarts::AMERICA_STEALTH_GLA.play(packages, rate, tools, |play, _| {
            Self::steps(play, [hijack, training])
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick, the hijack and the training in their
    /// slots.
    fn steps(
        play: &mut MatchPlay<'_>,
        [hijack, training]: [u8; 2],
    ) -> Result<HijackSteps, CheckFailure> {
        play.step();
        let crusader = play.first_owned(CRUSADER, AMERICA)?;
        let untrained = play.stat(crusader, SCALE)?;
        let center = play.first_owned(CENTER, AMERICA)?;
        let research = OrdersDirective::Slot {
            slot: training,
            target: ActionTarget::None,
        };
        play.until(center, research, |play| {
            Ok(play.stat(crusader, SCALE)? != untrained)
        })?;
        let trained = play.stat(crusader, SCALE)?;
        let (one, two) = (play.start(1)?, play.start(2)?);
        let middle = GroundPoint {
            x: (one.x + two.x) / Num::int(2),
            z: (one.z + two.z) / Num::int(2),
        };
        let near = GroundPoint {
            x: middle.x + Num::int(APART),
            z: middle.z,
        };
        let hijacker = play.nearest_owned(HIJACKER, GLA, near)?;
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
        // A tick past the hijack, so an entry that holds no longer has gone.
        play.step();
        Ok(HijackSteps {
            hijacked: taken.is_some(),
            spent: play.dead(hijacker),
            scales: [untrained, trained, play.stat(crusader, SCALE)?],
        })
    }
}
