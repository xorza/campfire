use std::collections::BTreeSet;
use std::num::NonZeroU32;

use campfire_harness::MatchUnits;
use campfire_package::ModePackages;

use crate::failure::CheckFailure;
use crate::match_play::{BaseStarts, MatchPlay, PlayTools, STEP_LIMIT};
use crate::pins::{DropZoneSteps, DropZoneTicks};

/// America's supply drop zone, its cargo plane, and the crate the plane drops.
const ZONE: &str = "americasupplydropzone";
const PLANE: &str = "americajetcargoplane";
const CRATE: &str = "supplydropzonecrate";

/// America's player slot in the play's match.
const AMERICA: u32 = 0;

/// The drop zone play on Tournament Desert (09-zero-hour.md, A drop zone's run is an interval;
/// 09-zero-hour.md, A crate object is a pickup): player 1, America, and player 2, China, each from
/// its base start, ordered nothing. America's base start holds a supply drop zone, whose cargo
/// plane flies in from the play area's edge nearest it after its interval, drops its crates, which
/// land by parachute on the zone, which takes each for its money, and flies off the map; the next
/// plane comes an interval after the first.
#[derive(Debug)]
pub(crate) struct DropZonePlay;

impl DropZonePlay {
    /// Plays the drop zone in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<DropZoneSteps> {
        let played = BaseStarts::AMERICA_CHINA.play(packages, rate, tools, Self::steps);
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, of `packages`, from its start's tick.
    fn steps(play: &mut MatchPlay<'_>, _: &ModePackages) -> Result<DropZoneSteps, CheckFailure> {
        play.step();
        play.first_owned(ZONE, AMERICA)?;
        let entered = play.step_until("the cargo plane's entry", |play| {
            play.owned(PLANE, AMERICA)
                .is_ok_and(|planes| !planes.is_empty())
        })?;
        let plane = play.first_owned(PLANE, AMERICA)?;
        let money = MatchUnits::of(play.game()).resource("money");
        let money = money.ok_or(CheckFailure::NoStep("the crates' money"))?;
        let mut brought = BTreeSet::new();
        let mut paid = 0;
        let mut taken = None;
        let mut left = None;
        for ticks in 1..=STEP_LIMIT {
            let before = play.owned(CRATE, AMERICA)?;
            let had = MatchUnits::of(play.game()).amount(AMERICA, money);
            play.step();
            let crates = play.owned(CRATE, AMERICA)?;
            brought.extend(crates.iter().copied());
            if before.iter().any(|unit| !crates.contains(unit)) {
                paid += MatchUnits::of(play.game()).amount(AMERICA, money) - had;
                taken = Some(ticks);
            }
            if left.is_none() && play.dead(plane) {
                left = Some(ticks);
            }
            // The plane drops nothing once gone, so the last crate taken then is its last.
            if crates.is_empty()
                && let (Some(taken), Some(left)) = (taken, left)
            {
                let again = taken.max(left)
                    + play.step_until("the next cargo plane's entry", |play| {
                        play.owned(PLANE, AMERICA)
                            .is_ok_and(|planes| !planes.is_empty())
                    })?;
                return Ok(DropZoneSteps {
                    ticks: DropZoneTicks {
                        entered,
                        taken,
                        left,
                    },
                    crates: brought.len(),
                    paid,
                    again,
                });
            }
        }
        Err(CheckFailure::NoStep("the crates' pickup"))
    }
}
