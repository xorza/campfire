use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_capabilities::{Directive, Order};
use campfire_common::PlayerSlot;
use campfire_harness::MatchUnits;
use campfire_math::Num;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_players::{OrderUnits, PlayersWorld};
use campfire_progression::{PerkBook, PlayerPerks, ProgressionDirective};
use campfire_sim::StableId;

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools};
use crate::pins::FrenzySteps;

/// China's command center and its power, the Red Guard it raises and the dozer it spares, and the
/// science that lets the power, which rank 3 lets.
const CENTER: &str = "chinacommandcenter";
const FRENZY: &str = "power_superweaponfrenzy";
const RED_GUARD: &str = "chinainfantryredguard";
const DOZER: &str = "chinavehicledozer";
const SCIENCE: &str = "science_frenzy1";

/// Frenzy's stat, which its modifiers add to every weapon's damage.
const STAT: &str = "frenzy_damage";

/// The player slot that casts Frenzy.
const CHINA: u32 = 0;

/// The farthest the dozer the play reads stands from the aim, Frenzy's `BonusRange`, so the
/// area's kinds, not its range, spare it.
const RANGE: Num = Num::int(200);

/// The Frenzy play on Tournament Desert (other-powers.md, A play starts at its power's rank;
/// other-powers.md, A frenzy is an area's timed modifier): player 1, China, from its base start at
/// rank 3, and player 2, America, from its own, ordered nothing but the play's orders. China
/// learns Frenzy by its points and casts it at a Red Guard: the Red Guard's damage rises by
/// Frenzy's first level for its time, while a dozer within its range, which may not attack, takes
/// none.
#[derive(Debug)]
pub(crate) struct FrenzyPlay;

impl FrenzyPlay {
    /// Plays Frenzy in a match of `packages` at `rate` ticks a second: its steps, or none, with
    /// each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<FrenzySteps> {
        let frenzy = match_play::slot(&packages, CENTER, FRENZY);
        let played = frenzy.and_then(|frenzy| {
            BaseStarts::CHINA_RANK_3_AMERICA
                .play(packages, rate, tools, |play, _| Self::steps(play, frenzy))
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick, Frenzy in the center's slot `frenzy`.
    fn steps(play: &mut MatchPlay<'_>, frenzy: u8) -> Result<FrenzySteps, CheckFailure> {
        play.step();
        let perk = play
            .game()
            .get_resource::<PerkBook>()
            .and_then(|book| book.names().named(SCIENCE))
            .ok_or(CheckFailure::NoPerk(SCIENCE))?;
        let learn = Order {
            units: OrderUnits::NONE,
            directive: Directive::from(ProgressionDirective::LearnPerk { perk }),
        };
        play.order(&[learn]);
        play.step();
        let player = play.game().player_entity(PlayerSlot::new(CHINA));
        let player = player.ok_or(CheckFailure::ProductionStart)?;
        let held = play.game().get::<PlayerPerks>(player);
        if !held.is_some_and(|held| held.holds(perk)) {
            return Err(CheckFailure::NoPerk(SCIENCE));
        }
        let center = play.first_owned(CENTER, CHINA)?;
        let guard = play.first_owned(RED_GUARD, CHINA)?;
        let at = MatchUnits::of(play.game()).position(guard);
        let dozer = Self::nearest(play, DOZER, guard)?;
        let cast = OrdersDirective::Slot {
            slot: frenzy,
            target: ActionTarget::Point(at),
        };
        play.order(&[Order::one(center, cast)]);
        play.step_until("Frenzy's landing", |play| {
            play.stat(guard, STAT)
                .is_ok_and(|raised| raised > Num::ZERO)
        })?;
        let raised = play.stat(guard, STAT)?;
        let spared = play.stat(dozer, STAT)?;
        let ended = play.step_until("Frenzy's end", |play| {
            play.stat(guard, STAT)
                .is_ok_and(|raised| raised == Num::ZERO)
        })?;
        Ok(FrenzySteps {
            raised,
            spared,
            held_ticks: ended - 1,
        })
    }

    /// The unit of `unit` of China nearest `to`; a failure when none stands within Frenzy's range.
    fn nearest(
        play: &MatchPlay<'_>,
        unit: &'static str,
        to: StableId,
    ) -> Result<StableId, CheckFailure> {
        let units = MatchUnits::of(play.game());
        let at = units.position(to);
        let distance = |id: StableId| (units.position(id) - at).length();
        let owned = play.owned(unit, CHINA)?;
        let nearest = owned.into_iter().min_by_key(|&id| distance(id));
        nearest
            .filter(|&id| distance(id) <= RANGE)
            .ok_or(CheckFailure::NoStep("a dozer within Frenzy's range"))
    }
}
