use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_units::SeenBy;
use campfire_values::Team;

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools};
use crate::pins::SpySteps;

/// America's strategy center and its cast of the CIA's intelligence.
const CENTER: &str = "americastrategycenter";
const INTELLIGENCE: &str = "power_superweaponciaintelligence";

/// The players' slots in the play's match.
const AMERICA: u32 = 0;
const CHINA: u32 = 1;

/// The spy play on Tournament Desert (other-powers.md, The CIA's intelligence is a timed spy;
/// 04-capabilities/vision.md, A type may spy): player 1, America, and player 2, China, each from
/// its base start, ordered nothing but the play's orders. America sees only the units about China's
/// nuclear missile launcher across the map; once its strategy center's power reloads, it casts the
/// CIA's intelligence, and America sees what China's units see, China's own among them, for its
/// 30 s, then only those again.
#[derive(Debug)]
pub(crate) struct SpyPlay;

impl SpyPlay {
    /// Plays the spy in a match of `packages` at `rate` ticks a second: its steps, or none, with
    /// each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<SpySteps> {
        let played = match_play::slot(&packages, CENTER, INTELLIGENCE).and_then(|slot| {
            BaseStarts::AMERICA_CHINA.play(packages, rate, tools, |play, _| Self::steps(play, slot))
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick, the intelligence in its slot `slot`.
    fn steps(play: &mut MatchPlay<'_>, slot: u8) -> Result<SpySteps, CheckFailure> {
        play.step();
        let center = play.first_owned(CENTER, AMERICA)?;
        let america = *MatchUnits::of(play.game())
            .unit(center)
            .get::<Team>()
            .expect("a unit's team");
        // The intelligence reloads from its center's start, as a superweapon's power does.
        let time = play.times(center).slot(slot);
        let ready = time
            .ok_or(CheckFailure::NoStep("the intelligence's slot"))?
            .ready_at;
        while play.tick() < ready {
            play.step();
        }
        // China's nuclear missile launcher shows itself and the units about it to every team
        // (04-capabilities/vision.md, A type may show itself), which the spy adds to.
        let seen = |play: &MatchPlay<'_>| Self::seen(play, america);
        let before = seen(play);
        let cast = OrdersDirective::Slot {
            slot,
            target: ActionTarget::None,
        };
        play.order_as(AMERICA, &[Order::one(center, cast)]);
        play.step_until("the spy", |play| seen(play) > before)?;
        let spied = seen(play);
        let held = play.step_until("the spy's end", |play| seen(play) <= before)?;
        Ok(SpySteps {
            before,
            spied,
            held,
        })
    }

    /// How many of China's living units `team` saw at the last Vision stage.
    fn seen(play: &MatchPlay<'_>, team: Team) -> usize {
        let units = MatchUnits::of(play.game());
        let china = units
            .all()
            .filter(|(_, unit)| MatchUnits::owned_by(unit, CHINA));
        china
            .filter(|(id, unit)| {
                let teams = unit.get::<SeenBy>().and_then(|seen| seen.get());
                !play.dead(*id) && teams.is_some_and(|teams| teams.contains(team))
            })
            .count()
    }
}
