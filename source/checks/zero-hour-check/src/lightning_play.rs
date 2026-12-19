use std::num::NonZeroU32;

use campfire_mode::{MatchCues, MatchFade, MatchMix};
use campfire_package::ModePackages;
use campfire_sim::SimComponent;
use campfire_units::UnitsWorld;

use crate::failure::CheckFailure;
use crate::match_play::{BaseStarts, MatchPlay, PlayTools};
use crate::pins::LightningSteps;

/// The most ticks the play waits for a bout's next flash: past a bout's widest gap, a draw of at
/// most 6 frames, and far short of the next bout's 15 s.
const FLASH_GAP: u64 = 7;

/// The lightning play on Eastern Everglades (09-zero-hour.md, A map's scripts run as its mode's):
/// player 1, America, and player 2, GLA, each from its base start. The map's rain scripts set
/// their sounds' volumes as the match starts, then flash and thunder in bouts, each a draw of
/// the script's stream apart.
#[derive(Debug)]
pub(crate) struct LightningPlay;

impl LightningPlay {
    /// Plays the lightning in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<LightningSteps> {
        let played = BaseStarts::AMERICA_GLA.play(packages, rate, tools, Self::steps);
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick: the volumes set after the first, then the
    /// first flash, its fade, and the flashes of its bout, each within `FLASH_GAP` of the last.
    fn steps(play: &mut MatchPlay<'_>, _: &ModePackages) -> Result<LightningSteps, CheckFailure> {
        let start = play.tick().get();
        play.step();
        let mix = Self::held::<MatchMix>(play).expect("the rain's scripts mix its sounds");
        let volumes = mix.sounds().iter().map(|held| held.volume).collect();
        play.step_until("the first flash", |play| Self::cues(play) > 0)?;
        let first_flash = play.tick().get() - start;
        let fade = Self::held::<MatchFade>(play).copied();
        let mut last = play.tick().get();
        while play.tick().get() - last <= FLASH_GAP {
            let cues = Self::cues(play);
            play.step();
            if Self::cues(play) > cues {
                last = play.tick().get();
            }
        }
        Ok(LightningSteps {
            volumes,
            first_flash,
            fade,
            flashes: Self::cues(play),
        })
    }

    /// The count of the cues `play`'s match gave.
    fn cues(play: &MatchPlay<'_>) -> u64 {
        Self::held::<MatchCues>(play).map_or(0, |cues| cues.log().given())
    }

    /// What `play`'s match holds of `T`, none before the first of it.
    fn held<'a, T: SimComponent>(play: &'a MatchPlay<'_>) -> Option<&'a T> {
        let game = play.game();
        game.get::<T>(game.match_entity()?)
    }
}
