use std::num::NonZeroU32;

use campfire_capabilities::Order;
use campfire_math::Num;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;

use crate::failure::CheckFailure;
use crate::match_play::{BaseStarts, MatchPlay, PlayTools};
use crate::pins::WallSteps;

/// America's tank that fires at the wall.
const CRUSADER: &str = "americatankcrusader";

/// America's slot in the play's match.
const AMERICA: u32 = 0;

/// The wall the Crusader fells, the arch its script kills, and the wall its script damages, by
/// their names on the map.
const FELLED: &str = "Wall 02";
const ARCH: &str = "Arch 1-2";
const NEIGHBOUR: &str = "Wall 03";

/// The most ticks the play runs past the wall's fall, past the tick the scripts' kill lands in.
const AFTER_FALL: u64 = 3;

/// The wall play on Fallen Empire (09-zero-hour.md, A map's scripts run as its mode's;
/// 09-zero-hour.md, The civilians' scripts run twice): player 1, America, and player 2, GLA, each
/// from its base start. America's Crusader fires at `FELLED` until it falls; the map's scripts
/// then kill `ARCH` and damage `NEIGHBOUR` by 600, once of each of the civilian list's two runs.
#[derive(Debug)]
pub(crate) struct WallPlay;

impl WallPlay {
    /// Plays the wall in a match of `packages` at `rate` ticks a second: its steps, or none, with
    /// each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<WallSteps> {
        let played = BaseStarts::AMERICA_GLA.play(packages, rate, tools, Self::steps);
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick.
    fn steps(play: &mut MatchPlay<'_>, _: &ModePackages) -> Result<WallSteps, CheckFailure> {
        play.step();
        let crusader = play.first_owned(CRUSADER, AMERICA)?;
        let felled = play.map_unit(FELLED)?;
        let arch = play.map_unit(ARCH)?;
        let neighbour = play.map_unit(NEIGHBOUR)?;
        let fire = OrdersDirective::ForceAttack { target: felled };
        play.order_as(AMERICA, &[Order::one(crusader, fire)]);
        play.step_until("the wall's fall", |play| play.dead(felled))?;
        let fall = play.tick().get();
        let mut arch_ticks = None;
        while play.tick().get() <= fall + AFTER_FALL {
            if arch_ticks.is_none() && play.dead(arch) {
                arch_ticks = Some(play.tick().get() - fall);
            }
            play.step();
        }
        Ok(WallSteps {
            arch_ticks,
            neighbour_life: play.life(neighbour).map(Num::floor),
        })
    }
}
