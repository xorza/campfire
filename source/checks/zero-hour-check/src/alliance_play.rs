use std::num::NonZeroU32;

use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_harness::{FixedSession, MatchUnits};
use campfire_mode::{
    MatchEnd, MatchTallies, ModeWorld, OptionPicks, OptionValue, PlayerSlotPick, TallyId, TeamPick,
};
use campfire_names::MatchNames;
use campfire_package::ModePackages;
use campfire_protocol::PlayerSlotPlan;
use campfire_sim::{SimWorld, StableId};
use campfire_units::{DamageHits, Owner, SeenBy, UnitsWorld};
use campfire_values::Team;

use crate::failure::CheckFailure;
use crate::match_play::{MatchPlay, PlayTools, START_MONEY};
use crate::pins::{AllianceEnd, FinalScore, HZ};

/// The most ticks the play's match runs.
const ALLIANCE_LIMIT: u64 = HZ * 60 * 20;

/// The allies, China and America, each the mode's attacker at its start, `Player_1_Start` and
/// `Player_2_Start`.
const ALLIES: [u32; 2] = [0, 1];

/// The 2v2 on Tournament Tundra of `START_MONEY` (08-sessions.md, A player slot's team is the
/// host's pick): China and America on `player_1`, each the mode's attacker from its standard start,
/// and two GLA players on `player_2`, whose bots play nothing, so a worker and a command center
/// each stand. The play pins what the allies' team sees of each ally's units as the match starts,
/// the hits the allies dealt each other and the enemies until the match ends or `ALLIANCE_LIMIT`
/// passes, and its end.
#[derive(Debug)]
pub(crate) struct AlliancePlay;

impl AlliancePlay {
    /// Plays the 2v2 in a match of `packages` at `rate` ticks a second: what it measured, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<AllianceEnd> {
        let played = Self::session(packages, rate)
            .and_then(|session| MatchPlay::play(&session, tools, Self::steps));
        match played {
            Ok(ended) => Some(ended),
            Err(failure) => {
                failures.push(failure);
                None
            }
        }
    }

    /// The session of the play of `packages` at `rate` ticks a second: four bots, each of its
    /// faction and its team.
    fn session(packages: ModePackages, rate: NonZeroU32) -> Result<FixedSession, CheckFailure> {
        let start_money: OptionValue = START_MONEY.parse().expect("the play's option");
        let picks = OptionPicks::named(&packages.data().options, &[start_money])
            .map_err(CheckFailure::Options)?;
        let factions: Vec<PlayerSlotPick> = [
            "0:faction=china",
            "1:faction=america",
            "2:faction=gla",
            "3:faction=gla",
        ]
        .map(|pick| pick.parse().expect("a player slot's pick reads"))
        .into();
        let teams: Vec<TeamPick> = ["0=player_1", "1=player_1", "2=player_2", "3=player_2"]
            .map(|pick| pick.parse().expect("a team pick reads"))
            .into();
        let session = FixedSession::planned(packages, [PlayerSlotPlan::Bot; 4])
            .rate(rate)
            .each_picked_in_order("start_place")
            .picked(picks.places())
            .player_slot_picked(&factions)
            .teamed(&teams);
        Ok(session)
    }

    /// The allies driven from their starts, what their team sees after the first tick, and the
    /// hits until the match ends or its limit.
    fn steps(
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
    ) -> Result<AllianceEnd, CheckFailure> {
        for ally in ALLIES {
            let home = play.start(ally + 1)?;
            play.drive_mode_bot(packages, ally, "attacker", home)?;
        }
        play.step();
        let world = play.game();
        let team = (world.team_of(PlayerSlot::new(ALLIES[0]))).ok_or(CheckFailure::FightStart)?;
        let seen = ALLIES.map(|ally| Self::seen(world, ally, team));
        let mut ally_hits = 0;
        let mut enemy_hits = 0;
        let end = loop {
            play.step();
            let world = play.game();
            for hit in world.resource::<DamageHits>() {
                let owners = [hit.source, hit.target].map(|unit| Self::owner(world, unit));
                match owners {
                    [Some(source), Some(target)] if source != target => {
                        if ALLIES.contains(&source) && ALLIES.contains(&target) {
                            ally_hits += 1;
                        } else if ALLIES.contains(&source) {
                            enemy_hits += 1;
                        }
                    }
                    _ => {}
                }
            }
            let end = world
                .match_entity()
                .and_then(|entity| world.get::<MatchEnd>(entity).copied());
            if end.is_some() || play.tick().get() >= ALLIANCE_LIMIT {
                break end;
            }
        };
        Ok(AllianceEnd {
            seen,
            ally_hits,
            enemy_hits,
            ended: end.map(|end| end.tick().get()),
            result: end.map(MatchEnd::result),
            scores: Self::scores(play.game()),
        })
    }

    /// Each player's row of the score screen, of the tallies the match's end holds; none before
    /// it ends.
    fn scores(world: &World) -> Vec<FinalScore> {
        let Some(tallies) =
            (world.match_entity()).and_then(|entity| world.get::<MatchTallies>(entity))
        else {
            return Vec::new();
        };
        let names = world.resource::<MatchNames>();
        let ids = FinalScore::TALLIES
            .map(|name| (names.named::<TallyId>(name)).expect("the rules package's tally"));
        let slots = (0..tallies.player_slots())
            .map(|slot| PlayerSlot::new(u32::try_from(slot).expect("player slots fit u32")));
        slots
            .map(|slot| FinalScore {
                counts: ids.map(|id| tallies.count(slot, id)),
                score: tallies.score(slot),
            })
            .collect()
    }

    /// How many of player `player_slot`'s units `team` sees, of how many it holds.
    fn seen(world: &World, player_slot: u32, team: Team) -> [usize; 2] {
        let owned = MatchUnits::of(world)
            .all()
            .filter(|(_, unit)| MatchUnits::owned_by(unit, player_slot));
        let mut held = 0;
        let mut seen = 0;
        for (_, unit) in owned {
            held += 1;
            let teams = unit.get::<SeenBy>().and_then(|seen| seen.get());
            if teams.is_some_and(|teams| teams.contains(team)) {
                seen += 1;
            }
        }
        [seen, held]
    }

    /// The player slot of the owner of `unit`; none for a unit gone or of no owner.
    fn owner(world: &World, unit: StableId) -> Option<u32> {
        let entity = world.entity_of(unit)?;
        let owner = world.get::<Owner>(entity)?;
        Some(owner.player_slot().get())
    }
}
