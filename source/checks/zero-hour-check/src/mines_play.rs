use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_capabilities::Order;
use campfire_combat::Mines;
use campfire_harness::MatchUnits;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_units::GroundPoint;

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools};
use crate::pins::MinesSteps;

/// China's command center and its research of the mines.
const CENTER: &str = "chinacommandcenter";

/// America's Crusader.
const CRUSADER: &str = "americatankcrusader";
const RESEARCH: &str = "research_upgrade_chinamines";

/// The players' slots in the play's match.
const AMERICA: u32 = 0;
const CHINA: u32 = 1;

/// The mines play on Tournament Desert (09-zero-hour.md, A mine's weapon strikes at
/// once): player 1, America, from its base start, and player 2, China, from its standard start,
/// whose command center no unit defends, ordered nothing but the play's orders. China's command
/// center researches its mines, which lie round it once the research ends; America's Crusader
/// drives at the center, and a mine goes off under it.
#[derive(Debug)]
pub(crate) struct MinesPlay;

impl MinesPlay {
    /// Plays the mines in a match of `packages` at `rate` ticks a second: its steps, or none, with
    /// each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<MinesSteps> {
        let research = match_play::slot(&packages, CENTER, RESEARCH);
        let played = research.and_then(|research| {
            BaseStarts::AMERICA_STANDARD_CHINA
                .play(packages, rate, tools, |play, _| Self::steps(play, research))
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick, the research in its slot `research`.
    fn steps(play: &mut MatchPlay<'_>, research: u8) -> Result<MinesSteps, CheckFailure> {
        play.step();
        let center = play.first_owned(CENTER, CHINA)?;
        let order = OrdersDirective::Slot {
            slot: research,
            target: ActionTarget::None,
        };
        play.order_as(CHINA, &[Order::one(center, order)]);
        play.step_until("the mines' research", |play| Self::left(play) > 0)?;
        let laid = Self::left(play);
        let crusader = play.first_owned(CRUSADER, AMERICA)?;
        let at = MatchUnits::of(play.game()).position(center);
        let drive = OrdersDirective::Move {
            to: GroundPoint { x: at.x, z: at.z },
        };
        play.order_as(AMERICA, &[Order::one(crusader, drive)]);
        play.run_until(|play| Self::left(play) < laid || play.dead(crusader));
        Ok(MinesSteps {
            laid,
            set_off: Self::left(play) < laid,
        })
    }

    /// The mines left in the match's minefields, of every side.
    fn left(play: &MatchPlay<'_>) -> u32 {
        let units = MatchUnits::of(play.game()).all();
        let mines = units.filter_map(|(_, unit)| unit.get::<Mines>());
        mines.map(|mines| u32::from(mines.left())).sum()
    }
}
