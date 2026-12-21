use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_airfields::Run;
use campfire_capabilities::Order;
use campfire_common::Tick;
use campfire_harness::MatchUnits;
use campfire_navigation::FliesOff;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::StableId;
use campfire_units::Life;

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools};
use crate::pins::GunshipSteps;

/// America's command center, its cast of the Spectre Gunship, the science that grants it, and the
/// gunship it sends.
const CENTER: &str = "americacommandcenter";
const POWER: &str = "power_superweaponspectregunship";
const SCIENCE: &str = "science_spectregunshipsolo";
const GUNSHIP: &str = "americajetspectregunship";

/// China's unit beside the dozer, which the gunship's howitzer strikes.
const SHELLED: &str = "chinacommandcenter";

/// The ticks between two looks of the gunship, its `HowitzerFiringRate` of 300 ms.
const LOOK_TICKS: u64 = 9;

/// The players' slots in the play's match.
const AMERICA: u32 = 0;
const CHINA: u32 = 1;

/// The Spectre Gunship's play on Tournament Desert (09-zero-hour.md, The Spectre Gunship is a run
/// that orbits): player 1, America, from its base start at rank 5, and player 2, China, from its
/// standard start, which no base defends, ordered nothing but the play's orders. America learns the
/// gunship's science and casts it from its command center at China's dozer; its one gunship flies
/// in, circles the dozer for its `OrbitTime`, looking for a target on the frames its look's
/// interval divides, kills the dozer, shells China's command center beside it, and flies off the
/// map.
#[derive(Debug)]
pub(crate) struct GunshipPlay;

impl GunshipPlay {
    /// Plays the gunship in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<GunshipSteps> {
        let played = match_play::slot(&packages, CENTER, POWER).and_then(|slot| {
            (BaseStarts::AMERICA_RANK_5_STANDARD_CHINA)
                .play(packages, rate, tools, |play, _| Self::steps(play, slot))
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick, the power in the center's slot `slot`.
    fn steps(play: &mut MatchPlay<'_>, slot: u8) -> Result<GunshipSteps, CheckFailure> {
        play.step();
        play.learn(AMERICA, SCIENCE)?;
        let center = play.first_owned(CENTER, AMERICA)?;
        let struck = play.first_owned(match_play::CHINA_DOZER, CHINA)?;
        let shelled = play.first_owned(SHELLED, CHINA)?;
        let at = MatchUnits::of(play.game()).position(struck);
        let living = Self::living(play);
        let cast = OrdersDirective::Slot {
            slot,
            target: ActionTarget::Point(at),
        };
        play.order(&[Order::one(center, cast)]);
        play.step_until("the gunship's flight", |play| {
            play.owned(GUNSHIP, AMERICA)
                .is_ok_and(|owned| !owned.is_empty())
        })?;
        let gunships = play.owned(GUNSHIP, AMERICA)?;
        let gunship = *gunships.first().expect("a gunship flies");
        play.step_until("the gunship's orbit", |play| {
            !play.dead(gunship) && Self::circles_until(play, gunship).is_some()
        })?;
        // The tick it ran last, which `tick` names the one after.
        let circled = play.tick().get() - 1;
        let until = Self::circles_until(play, gunship).expect("the gunship circles");
        // Its gun aims at what its look found in the look's own tick.
        let aimed = play.step_until("the gunship's aim", |play| {
            !play.dead(gunship) && play.progress(gunship).attack_target().is_some()
        })?;
        play.step_until("the gunship's departure", |play| {
            play.dead(gunship) || Self::circles_until(play, gunship).is_none()
        })?;
        let departed = play.tick().get() - 1;
        let flies_off = !play.dead(gunship)
            && MatchUnits::of(play.game())
                .unit(gunship)
                .contains::<FliesOff>();
        let killed = living - Self::living(play);
        play.step_until("the gunship's exit", |play| play.dead(gunship))?;
        let life = play
            .life_of(shelled)
            .ok_or(CheckFailure::NoStep("China's command center"))?;
        Ok(GunshipSteps {
            gunships: gunships.len(),
            circled_ticks: until.get() - circled,
            departed_on_time: departed == until.get() && flies_off,
            first_look: (circled + aimed).is_multiple_of(LOOK_TICKS),
            killed,
            shelled_life: (life.max() - life.current()).floor(),
        })
    }

    /// The tick `gunship`'s run circles until, once it circles.
    fn circles_until(play: &MatchPlay<'_>, gunship: StableId) -> Option<Tick> {
        let gunship = MatchUnits::of(play.game()).unit(gunship);
        gunship.get::<Run>().and_then(Run::circles_until)
    }

    /// The count of player 2's living units.
    fn living(play: &MatchPlay<'_>) -> usize {
        let units = MatchUnits::of(play.game()).all();
        units
            .filter(|(_, unit)| MatchUnits::owned_by(unit, CHINA))
            .filter(|(_, unit)| unit.get::<Life>().is_some_and(|life| !life.is_empty()))
            .count()
    }
}
