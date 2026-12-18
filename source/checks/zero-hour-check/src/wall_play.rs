use std::num::NonZeroU32;

use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_math::Num;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::StableId;
use campfire_units::Units;
use campfire_values::UnitType;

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

/// The wall play on Fallen Empire (map-scripts.md, A map's scripts run as its mode's;
/// map-scripts.md, The civilians' scripts run twice): player 1, America, and player 2, GLA, each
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
    fn steps(play: &mut MatchPlay<'_>, packages: &ModePackages) -> Result<WallSteps, CheckFailure> {
        play.step();
        let crusader = play.first_owned(CRUSADER, AMERICA)?;
        let felled = Self::named(play, packages, FELLED)?;
        let arch = Self::named(play, packages, ARCH)?;
        let neighbour = Self::named(play, packages, NEIGHBOUR)?;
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

    /// The unit the map places of the name `name`, its holder: the living unit of its type
    /// nearest where the map places it; a failure for a name the map holds none of.
    fn named(
        play: &MatchPlay<'_>,
        packages: &ModePackages,
        name: &'static str,
    ) -> Result<StableId, CheckFailure> {
        let placed = (packages.map().units.iter())
            .find(|unit| unit.name.as_deref() == Some(name))
            .ok_or(CheckFailure::NoStep(name))?;
        let world = play.game();
        let kind = placed.unit_type.as_str();
        let unit_type: UnitType =
            Units::type_named(world, kind).ok_or(CheckFailure::NoStep(name))?;
        let at = (placed.position.position()).ok_or(CheckFailure::NoStep(name))?;
        let units = MatchUnits::of(world);
        let of_type = (units.all()).filter(|(_, unit)| unit.get::<UnitType>() == Some(&unit_type));
        let off = |&(id, _): &(StableId, _)| (units.position(id) - at).ground().length();
        let (unit, _) = of_type.min_by_key(off).ok_or(CheckFailure::NoStep(name))?;
        Ok(unit)
    }
}
