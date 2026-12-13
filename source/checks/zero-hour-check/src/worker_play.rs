use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_harness::MatchUnits;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::StableId;
use campfire_values::UnitTags;

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, BuildingDozer, MatchPlay, PlannedBuilding, PlayTools};
use crate::pins::WorkerSteps;

/// GLA's worker, and its black market, which researches the worker's shoes.
const WORKER: &str = "glainfantryworker";
const MARKET: &str = "glablackmarket";
const SHOES: &str = "research_upgrade_glaworkershoes";

/// The stats the shoes raise: the worker's speed, and what its delivery pays beside its boxes.
const SPEED: &str = "move_speed";
const BONUS: &str = "supply_bonus";

/// The worker's researches of its fake set and of its own, and the tag its fake set gives.
const FAKE_SET: &str = "research_upgrade_glaworkerfakecommandset";
const OWN_SET: &str = "research_upgrade_glaworkerrealcommandset";
const FAKE_TAG: &str = "upgrade_glaworkerfakecommandset_commandset";

/// The fake barracks, the worker's build of it, its research of the real one, and the real one.
const FAKE: &str = "fakeglabarracks";
const BUILD_FAKE: &str = "build_fakeglabarracks";
const BECOME_REAL: &str = "research_upgrade_becomerealglabarracks";
const REAL: &str = "glabarracks";

/// Where the worker builds the fake: 360 m along −z from `Player_1_Start`, past its base's
/// buildings and in its sight, at GLA's `PlacementViewAngle` of −45°.
const FAKE_AT: [i64; 3] = [1000, -950, -45];

/// The worker play on Tournament Desert (09-zero-hour.md, An upgraded locomotor is a modifier;
/// 04-capabilities/production.md, A gatherer's delivery may take a bonus; 09-zero-hour.md, An
/// upgrade's set builds what it shows; 04-capabilities/actions.md, A replace is an effect): player
/// 1, GLA, and player 2, America, each from its base start, ordered nothing but the play's orders.
/// GLA's black market researches the worker's shoes, which raise its speed and its delivery's
/// bonus; the worker builds a fake barracks, which researches its real one and becomes it in its
/// place; and the worker takes its fake set, its own, and its fake set again, each purging the
/// other.
#[derive(Debug)]
pub(crate) struct WorkerPlay;

/// The slots of the actions the play orders, in their units' command sets.
#[derive(Debug, Clone, Copy)]
struct WorkerSlots {
    shoes: u8,
    fake_set: u8,
    own_set: u8,
    become_real: u8,
}

impl WorkerPlay {
    /// Plays the worker in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<WorkerSteps> {
        let slots = WorkerSlots::of(&packages)
            .map_err(|failure| failures.push(failure))
            .ok()?;
        let played = BaseStarts::GLA_AMERICA.play(packages, rate, tools, |play, packages| {
            Self::steps(play, packages, slots)
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play` of `packages`, from its start's tick, its actions in `slots`.
    fn steps(
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
        slots: WorkerSlots,
    ) -> Result<WorkerSteps, CheckFailure> {
        play.step();
        // The second worker, as the base start encloses the first in its buildings.
        let [_, worker, ..] = play.owned(WORKER, 0)?[..] else {
            return Err(CheckFailure::NoStartUnit {
                player_slot: 0,
                unit: WORKER,
            });
        };
        let market = play.first_owned(MARKET, 0)?;
        let slow = play.stat(worker, SPEED)?;
        play.until(market, Self::research(slots.shoes), |play| {
            Ok(play.stat(worker, SPEED)? != slow)
        })?;
        let speeds = [slow, play.stat(worker, SPEED)?];
        let bonus = play.stat(worker, BONUS)?;
        let builder = BuildingDozer {
            unit: WORKER,
            id: worker,
        };
        let fake = PlannedBuilding {
            unit: FAKE,
            action: BUILD_FAKE,
            at: FAKE_AT,
        };
        play.build(packages, builder, fake)?;
        let fake = play.first_owned(FAKE, 0)?;
        let place = MatchUnits::of(play.game()).position(fake);
        let reals = play.owned(REAL, 0)?;
        play.until(fake, Self::research(slots.become_real), |play| {
            Ok(play.dead(fake))
        })?;
        let mut sets = [false; 3];
        for (set, slot) in sets
            .iter_mut()
            .zip([slots.fake_set, slots.own_set, slots.fake_set])
        {
            let fake = slot == slots.fake_set;
            let took = play.until(worker, Self::research(slot), |play| {
                Ok(Self::faked(play, worker) == fake)
            });
            *set = took.is_ok() && Self::faked(play, worker);
        }
        let made = play.owned(REAL, 0)?;
        let units = MatchUnits::of(play.game());
        let mut new = made.iter().filter(|real| !reals.contains(real));
        let real = new
            .next()
            .is_some_and(|&real| units.position(real) == place)
            && new.next().is_none();
        Ok(WorkerSteps {
            speeds,
            bonus,
            sets,
            real,
        })
    }

    /// The research of `slot`, of no target.
    const fn research(slot: u8) -> OrdersDirective {
        OrdersDirective::Slot {
            slot,
            target: ActionTarget::None,
        }
    }

    /// Whether `worker` holds the tag of its fake set.
    fn faked(play: &MatchPlay<'_>, worker: StableId) -> bool {
        let units = MatchUnits::of(play.game());
        let tag = units.tag(FAKE_TAG);
        let tags = units.unit(worker).get::<UnitTags>();
        tag.zip(tags)
            .is_some_and(|(tag, tags)| tags.tags.contains(tag))
    }
}

impl WorkerSlots {
    /// The slots of the play's actions in `packages`; a failure when the mode lacks one.
    fn of(packages: &ModePackages) -> Result<Self, CheckFailure> {
        Ok(Self {
            shoes: match_play::slot(packages, MARKET, SHOES)?,
            fake_set: match_play::slot(packages, WORKER, FAKE_SET)?,
            own_set: match_play::slot(packages, WORKER, OWN_SET)?,
            become_real: match_play::slot(packages, FAKE, BECOME_REAL)?,
        })
    }
}
