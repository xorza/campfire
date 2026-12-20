use std::num::NonZeroU32;

use campfire_capabilities::Order;
use campfire_common::Tick;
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

/// The wall the Crusader fires at, and the arch the map's scripts kill as it falls, by their names
/// on the map.
const WALL: &str = "Wall 02";
const ARCH: &str = "Arch 1-2";

/// The shots the Crusader fires at the wall.
const SHOTS: usize = 4;

/// The wall play on Fallen Empire (campaign.md, A placed unit's state is its params): player 1,
/// America, and player 2, GLA, each from its base start. America's Crusader fires at `WALL`, which
/// the map places indestructible, so it stands whole, and `ARCH` with it.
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
        let wall = play.map_unit(WALL)?;
        let arch = play.map_unit(ARCH)?;
        let ready = |play: &MatchPlay<'_>| -> Vec<Tick> {
            let times = play.times(crusader).iter();
            times.map(|time| time.ready_at).collect()
        };
        let mut before = ready(play);
        let fire = OrdersDirective::ForceAttack { target: wall };
        play.order_as(AMERICA, &[Order::one(crusader, fire)]);
        for _ in 0..SHOTS {
            play.step_until("a shot at the wall", |play| ready(play) != before)?;
            before = ready(play);
        }
        Ok(WallSteps {
            wall_life: play.life(wall).map(Num::floor),
            arch_stands: !play.dead(arch),
        })
    }
}
