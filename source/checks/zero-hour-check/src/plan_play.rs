use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::StableId;
use campfire_stats::{Modifiers, Stats};
use campfire_values::{ModifierId, PackageIndex};

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools};
use crate::pins::PlanSteps;

/// America's strategy center, its casts of Bombardment and Hold the Line, and the Crusader, a
/// member of each plan.
const CENTER: &str = "americastrategycenter";
const BOMBARDMENT: &str = "plan_bombardment_americastrategycenter";
const HOLD: &str = "plan_hold_the_line_americastrategycenter";
const CRUSADER: &str = "americatankcrusader";

/// The player modifiers each plan gives its player's members.
const BOMBARDMENT_MEMBERS: &str = "plan_bombardment_members";
const HOLD_MEMBERS: &str = "plan_hold_the_line_members";

/// America's player slot in the play's match.
const AMERICA: u32 = 0;

/// The battle plan play on Tournament Desert (09-zero-hour.md, A battle plan is a cast and a
/// chain of modifiers; 09-zero-hour.md, A plan's bonuses are its player's modifier): player 1,
/// America, and player 2, China, each from its base start, ordered nothing but the play's orders.
/// America's strategy center unpacks Bombardment, whose bonuses its Crusader then holds; then it
/// changes to Hold the Line, which paralyzes the Crusader, packs Bombardment and unpacks Hold the
/// Line, whose bonuses the Crusader then holds in Bombardment's place.
#[derive(Debug)]
pub(crate) struct PlanPlay;

impl PlanPlay {
    /// Plays the battle plans in a match of `packages` at `rate` ticks a second: its steps, or
    /// none, with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<PlanSteps> {
        let played = BaseStarts::AMERICA_CHINA.play(packages, rate, tools, Self::steps);
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, of `packages`, from its start's tick.
    fn steps(play: &mut MatchPlay<'_>, packages: &ModePackages) -> Result<PlanSteps, CheckFailure> {
        play.step();
        let center = play.first_owned(CENTER, AMERICA)?;
        let crusader = play.first_owned(CRUSADER, AMERICA)?;
        let modifier = |name| {
            Stats::modifier(play.game(), PackageIndex::MODE, name)
                .ok_or(CheckFailure::NoModifier(name))
        };
        let members = [modifier(BOMBARDMENT_MEMBERS)?, modifier(HOLD_MEMBERS)?];
        let cast = |action| -> Result<Order, CheckFailure> {
            let slot = match_play::slot(packages, CENTER, action)?;
            let target = ActionTarget::None;
            Ok(Order::one(center, OrdersDirective::Slot { slot, target }))
        };
        play.order(&[cast(BOMBARDMENT)?]);
        let bombardment = play.step_until("Bombardment's unpack", |play| {
            Self::held(play, crusader, members)[0]
        })?;
        let bombarding = Self::held(play, crusader, members);
        play.order(&[cast(HOLD)?]);
        play.step();
        let paralyzed = play.blocks_attacks(crusader);
        let paralysis = 1 + play.step_until("the plan's paralysis", |play| {
            !play.blocks_attacks(crusader)
        })?;
        let hold = paralysis
            + play.step_until("Hold the Line's unpack", |play| {
                Self::held(play, crusader, members)[1]
            })?;
        Ok(PlanSteps {
            bombardment,
            bombarding,
            paralyzed,
            paralysis,
            hold,
            holding: Self::held(play, crusader, members),
        })
    }

    /// Which of `modifiers` `unit`, which the match holds, carries.
    fn held(play: &MatchPlay<'_>, unit: StableId, modifiers: [ModifierId; 2]) -> [bool; 2] {
        let units = MatchUnits::of(play.game());
        let carried = units.unit(unit).get::<Modifiers>();
        modifiers.map(|modifier| {
            carried.is_some_and(|carried| carried.iter().any(|held| held.instance.id == modifier))
        })
    }
}
