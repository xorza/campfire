use std::collections::BTreeMap;
use std::num::NonZeroU32;

use campfire_common::DeclaredName;
use campfire_harness::{FixedSession, MatchUnits};
use campfire_mode::MapPlays;
use campfire_package::ModePackages;
use campfire_production::Site;
use campfire_projectiles::Projectile;
use campfire_units::{Life, Owner, UnitsWorld};
use campfire_values::{Relation, Team};

use crate::failure::CheckFailure;
use crate::match_play::{MatchPlay, PlayTools};
use crate::pins::SidesSteps;

/// The sides play on the USA's first mission: each named side a player of its own team, the human
/// side's a person's and every other's a bot's that does nothing (campaign.md, A side is a player
/// of its own team), its scripts run for a tick at the normal level (campaign.md, Every side's
/// list runs). The play pins how many units each side
/// and the neutral side hold as the match starts, and how the person's side regards each other
/// (campaign.md, A pair's relation is either side's, an enemy's first).
#[derive(Debug)]
pub(crate) struct SidesPlay;

impl SidesPlay {
    /// Plays the match of `packages` at `rate` ticks a second: what it measured, or none, with
    /// each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<SidesSteps> {
        let session = FixedSession::of_map(packages).rate(rate);
        let played = MatchPlay::play(&session, tools, |play, packages| {
            Ok(Self::steps(play, packages))
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The sides' units and the person's relations after the match's first tick.
    fn steps(play: &mut MatchPlay<'_>, packages: &ModePackages) -> SidesSteps {
        play.step();
        let players = &packages.map().players;
        let teams = &packages.manifest().teams;
        let team = |name: &DeclaredName| {
            let at = teams.iter().position(|team| team.name == *name);
            let at = at.expect("a map's player is of a mode's team");
            Team::new(u8::try_from(at).expect("a team index fits u8"))
        };
        let world = play.game();
        let live = MatchUnits::of(world).all().filter(|(_, unit)| {
            !unit.contains::<Site>()
                && !unit.contains::<Projectile>()
                && unit.get::<Life>().is_none_or(|life| !life.is_empty())
        });
        let mut units = BTreeMap::new();
        let mut neutral = 0;
        for (_, unit) in live {
            match unit.get::<Owner>() {
                Some(owner) => {
                    let at = usize::try_from(owner.player_slot().get()).expect("a slot");
                    *units.entry(players[at].name.clone()).or_insert(0) += 1;
                }
                None => neutral += 1,
            }
        }
        let person = players
            .iter()
            .find(|player| player.plays == MapPlays::Person);
        let person = person.expect("a map's players hold the person's");
        let relations = world.relations();
        let regards: BTreeMap<String, Relation> = (players.iter())
            .filter(|player| player.name != person.name)
            .map(|player| {
                let relation = relations.between(team(&person.team), team(&player.team));
                (player.name.clone(), relation)
            })
            .collect();
        SidesSteps {
            units,
            neutral,
            regards,
        }
    }
}
