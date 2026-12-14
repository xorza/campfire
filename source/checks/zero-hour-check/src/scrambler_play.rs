use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_capabilities::{Directive, Order};
use campfire_common::PlayerSlot;
use campfire_harness::MatchUnits;
use campfire_names::MatchNames;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_players::{OrderUnits, PlayersWorld};
use campfire_progression::{PerkBook, PlayerPerks, ProgressionDirective};
use campfire_sim::StableId;
use campfire_values::{Tag, UnitTags};
use campfire_vision::Vision;

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools};
use crate::pins::ScramblerSteps;

/// GLA's command center and its power, the Rebel it hides, and the science that lets the power,
/// which rank 5 lets.
const CENTER: &str = "glacommandcenter";
const SCRAMBLER: &str = "power_superweapongpsscrambler";
const REBEL: &str = "glainfantryrebel";
const SCIENCE: &str = "science_gpsscrambler";

/// The tag a grant gives, which a stealth that is not innate requires as it does its upgrade's.
const GRANTED: &str = "stealth_granted";

/// The player slot that casts the GPS Scrambler.
const GLA: u32 = 0;

/// The GPS Scrambler play on Tournament Desert (other-powers.md, A play starts at its power's
/// rank; other-powers.md, A grant is a modifier of no end): player 1, GLA, from its base start at
/// rank 5, and player 2, America, from its own, ordered nothing but the play's orders. GLA learns
/// the GPS Scrambler by its points and casts it at a Rebel, which holds no camouflage: the Rebel
/// takes the grant and hides, while the command center within its radius, of no kind it grants,
/// takes none.
#[derive(Debug)]
pub(crate) struct ScramblerPlay;

impl ScramblerPlay {
    /// Plays the GPS Scrambler in a match of `packages` at `rate` ticks a second: its steps, or
    /// none, with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<ScramblerSteps> {
        let scrambler = match_play::slot(&packages, CENTER, SCRAMBLER);
        let played = scrambler.and_then(|scrambler| {
            BaseStarts::GLA_RANK_5_AMERICA.play(packages, rate, tools, |play, _| {
                Self::steps(play, scrambler)
            })
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick, the GPS Scrambler in the center's slot
    /// `scrambler`.
    fn steps(play: &mut MatchPlay<'_>, scrambler: u8) -> Result<ScramblerSteps, CheckFailure> {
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
        let player = play.game().player_entity(PlayerSlot::new(GLA));
        let player = player.ok_or(CheckFailure::ProductionStart)?;
        let held = play.game().get::<PlayerPerks>(player);
        if !held.is_some_and(|held| held.holds(perk)) {
            return Err(CheckFailure::NoPerk(SCIENCE));
        }
        let granted = play.game().resource::<MatchNames>().tags().named(GRANTED);
        let granted = granted.ok_or(CheckFailure::NoStep("the grant's tag"))?;
        let center = play.first_owned(CENTER, GLA)?;
        let rebel = play.first_owned(REBEL, GLA)?;
        let hid_before = Self::holds(play, rebel, Vision::HIDING.tag());
        let at = MatchUnits::of(play.game()).position(rebel);
        let cast = OrdersDirective::Slot {
            slot: scrambler,
            target: ActionTarget::Point(at),
        };
        play.order(&[Order::one(center, cast)]);
        play.step_until("the GPS Scrambler's grant", |play| {
            Self::holds(play, rebel, granted)
        })?;
        let spared = !Self::holds(play, center, granted);
        let hid_ticks = play.step_until("the Rebel's hiding", |play| {
            Self::holds(play, rebel, Vision::HIDING.tag())
        })?;
        Ok(ScramblerSteps {
            hid_before,
            spared,
            hid_ticks,
        })
    }

    /// Whether `unit` holds `tag`.
    fn holds(play: &MatchPlay<'_>, unit: StableId, tag: Tag) -> bool {
        let units = MatchUnits::of(play.game());
        let tags = units.unit(unit).get::<UnitTags>();
        tags.is_some_and(|tags| tags.tags.contains(tag))
    }
}
