use std::collections::BTreeMap;
use std::num::NonZeroU32;

use campfire_harness::{FixedSession, MatchUnits};
use campfire_mode::{OptionPicks, OptionValue, PlayerSlotPick};
use campfire_names::MatchNames;
use campfire_package::ModePackages;
use campfire_production::Site;
use campfire_protocol::PlayerSlotPlan;
use campfire_units::Life;
use campfire_values::UnitType;

use crate::failure::CheckFailure;
use crate::match_play::{MatchPlay, PlayTools, START_MONEY};
use crate::pins::{HZ, SkirmishAiBases};

/// The ticks the play's match runs: five minutes, past the first factory and the first defenses
/// of each faction's build list.
const SKIRMISH_AI_TICKS: u64 = HZ * 60 * 5;

/// The skirmish AI at each level, each of another faction, on Tournament Tundra of `START_MONEY`,
/// each player its own team: America at `hard`, China at `medium` and GLA at `easy`, each from
/// its standard start (skirmish-ai.md, Three levels). The play pins what each holds after
/// `SKIRMISH_AI_TICKS`, the most operations one think ran and what each bot's orders dropped.
#[derive(Debug)]
pub(crate) struct SkirmishAiPlay;

impl SkirmishAiPlay {
    /// The bots, by player slot: its level and its faction.
    const BOTS: [[&str; 2]; 3] = [["hard", "america"], ["medium", "china"], ["easy", "gla"]];

    /// Plays the match of `packages` at `rate` ticks a second: what it measured, or none, with
    /// each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<SkirmishAiBases> {
        let played = Self::session(packages, rate)
            .and_then(|session| MatchPlay::play(&session, tools, Self::steps));
        match played {
            Ok(end) => Some(end),
            Err(failure) => {
                failures.push(failure);
                None
            }
        }
    }

    /// The session of the play of `packages` at `rate` ticks a second: a bot of each faction.
    fn session(packages: ModePackages, rate: NonZeroU32) -> Result<FixedSession, CheckFailure> {
        let start_money: OptionValue = START_MONEY.parse().expect("the play's option");
        let picks = OptionPicks::named(&packages.data().options, &[start_money])
            .map_err(CheckFailure::Options)?;
        let factions: Vec<PlayerSlotPick> = (Self::BOTS.iter().zip(0..))
            .map(|([_, faction], slot)| format!("{slot}:faction={faction}"))
            .map(|pick| pick.parse().expect("a player slot's pick reads"))
            .collect();
        let session = FixedSession::planned(packages, [PlayerSlotPlan::Bot; 3])
            .rate(rate)
            .each_picked_in_order("start_place")
            .picked(picks.places())
            .player_slot_picked(&factions);
        Ok(session)
    }

    /// The bots driven from their starts for `SKIRMISH_AI_TICKS`, and what each holds then.
    fn steps(
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
    ) -> Result<SkirmishAiBases, CheckFailure> {
        for ([level, _], slot) in Self::BOTS.iter().zip(0..) {
            let home = play.start(slot + 1)?;
            play.drive_mode_bot(packages, slot, level, home)?;
        }
        while play.tick().get() < SKIRMISH_AI_TICKS {
            play.step();
        }
        let slots = 0..u32::try_from(Self::BOTS.len()).expect("three bots");
        Ok(SkirmishAiBases {
            held: slots.clone().map(|slot| Self::held(play, slot)).collect(),
            think_ops: play.think_ops(),
            drops: slots.map(|slot| play.drops(slot)).collect(),
        })
    }

    /// How many units of each type player `player_slot` holds, each whole and alive, by the
    /// type's name.
    fn held(play: &MatchPlay<'_>, player_slot: u32) -> BTreeMap<String, usize> {
        let world = play.game();
        let names = world.resource::<MatchNames>();
        let types = names.table::<UnitType>().expect("a match names its types");
        let mut held = BTreeMap::new();
        let owned = MatchUnits::of(world).all().filter(|(_, unit)| {
            MatchUnits::owned_by(unit, player_slot)
                && !unit.contains::<Site>()
                && unit.get::<Life>().is_none_or(|life| !life.is_empty())
        });
        for (_, unit) in owned {
            let typed = *unit.get::<UnitType>().expect("a unit has its type");
            let name = types.name(typed).expect("a type of the match is named");
            *held.entry(name.to_owned()).or_insert(0) += 1;
        }
        held
    }
}
