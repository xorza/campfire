use std::num::NonZeroU32;

use campfire_package::ModePackages;
use campfire_production::Node;
use campfire_sim::SimWorld;

use crate::failure::CheckFailure;
use crate::match_play::{BaseStarts, MatchPlay, PlayTools};
use crate::pins::DockSteps;

/// Tournament Desert's supply docks its scripts set the value of, by their names on the map:
/// the corners' to 20,000, the north's and the south's to 40,000.
const DOCKS: [&str; 4] = [
    "Supply Dock SE Corner",
    "Supply Dock NW Corner",
    "SupplyDockNorth",
    "SupplyDockSouth",
];

/// The ticks the play runs: the scripts' first, and the one their sets land in.
const TICKS: u32 = 2;

/// The dock play on Tournament Desert (09-zero-hour.md, A map's scripts run as its mode's): player
/// 1, America, and player 2, GLA, each from its base start; the map's scripts set its docks'
/// values as the match starts, and the play reads what each holds.
#[derive(Debug)]
pub(crate) struct DockPlay;

impl DockPlay {
    /// Plays the docks in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<DockSteps> {
        let played = BaseStarts::AMERICA_GLA.play(packages, rate, tools, Self::steps);
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick.
    fn steps(play: &mut MatchPlay<'_>, _: &ModePackages) -> Result<DockSteps, CheckFailure> {
        for _ in 0..TICKS {
            play.step();
        }
        let mut amounts = [None; DOCKS.len()];
        for (amount, name) in amounts.iter_mut().zip(DOCKS) {
            let dock = play.map_unit(name)?;
            let world = play.game();
            let node = world
                .entity_of(dock)
                .and_then(|dock| world.get::<Node>(dock));
            *amount = node.map(|node| node.amount());
        }
        Ok(DockSteps { amounts })
    }
}
