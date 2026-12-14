use std::num::NonZeroU32;

use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_units::GroundPoint;

use crate::failure::CheckFailure;
use crate::match_play::{BaseStarts, MatchPlay, PlayTools, STEP_LIMIT};
use crate::pins::BountySteps;

/// The players' slots in the play's match.
const GLA: u32 = 0;
const AMERICA: u32 = 1;

/// GLA's science of its first bounty, its command center, and America's Ranger, whose death pays
/// it.
const SCIENCE: &str = "science_cashbounty1";
const CENTER: &str = "glacommandcenter";
const RANGER: &str = "americainfantryranger";

/// The bounty play on Tournament Desert (04-capabilities/games.md, A bounty is its center's
/// upgrade; 04-capabilities/games.md, A kill's bounty): player 1, GLA, from its base start at rank
/// 3, and player 2, America, from its own, ordered nothing but the play's orders. GLA learns its
/// first Cash Bounty, which its command center raises its share to, and America's Ranger walks to
/// that center, where GLA's base, ordered nothing, kills him and GLA takes its share of his cost.
#[derive(Debug)]
pub(crate) struct BountyPlay;

impl BountyPlay {
    /// Plays the bounty in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<BountySteps> {
        let played = (BaseStarts::GLA_RANK_3_AMERICA)
            .play(packages, rate, tools, |play, _| Self::steps(play));
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick.
    fn steps(play: &mut MatchPlay<'_>) -> Result<BountySteps, CheckFailure> {
        play.step();
        play.learn(GLA, SCIENCE)?;
        let center = play.first_owned(CENTER, GLA)?;
        let ranger = play.first_owned(RANGER, AMERICA)?;
        let units = MatchUnits::of(play.game());
        let at = units.position(center);
        let money = units.resource("money");
        let money = money.ok_or(CheckFailure::NoStep("the bounty's money"))?;
        let walk = OrdersDirective::Move {
            to: GroundPoint { x: at.x, z: at.z },
        };
        play.order_as(AMERICA, &[Order::one(ranger, walk)]);
        // The bounty's tick is the one the Ranger dies in, as GLA earns by no other means.
        let amount = |play: &MatchPlay<'_>| MatchUnits::of(play.game()).amount(GLA, money);
        for _ in 0..STEP_LIMIT {
            let before = amount(play);
            play.step();
            if play.dead(ranger) {
                return Ok(BountySteps {
                    paid: amount(play) - before,
                });
            }
        }
        Err(CheckFailure::NoStep("the Ranger's death"))
    }
}
