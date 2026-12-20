use std::collections::BTreeSet;

use bevy_ecs::resource::Resource;
use bevy_ecs::system::Local;
use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_names::{MatchNames, Teams};
use campfire_production::MadeUnits;
use campfire_sim::{EntityIndex, SimResource, SimTick};
use campfire_units::{Deaths, Owner, UnitsWorld};
use campfire_values::{NameId, Relation, Relations, Team, UnitTags};
use serde::{Deserialize, Serialize};

use crate::tally_book::{Counts, TallyBook};
use crate::tally_id::TallyId;

/// Each player slot's count of each tally that production's units and the deaths count, by
/// player slot, then by tally, as the server keeps them until the match's end publishes them
/// (04-capabilities/games.md, The tallies are the server's until the end). State: a save keeps it, and the
/// verifier's hash holds it. A tally of gains counts none here, as the player's resources total
/// them. Beside the counts, what the mode's script set of them: the tallies that count no more
/// (04-capabilities/games.md, A mode pauses a tally), and the player slots whose score the end
/// shows no one (04-capabilities/games.md, A player's score may be left out).
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tallies {
    /// By player slot, then by tally, as many rows as hold a count.
    counts: Vec<i64>,
    paused: BTreeSet<TallyId>,
    hidden: BTreeSet<PlayerSlot>,
}

/// A count to add: the player slot, and the tally's place in the mode's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Counted {
    player_slot: PlayerSlot,
    tally: usize,
}

impl Tallies {
    /// The count of player `player_slot` of the tally at `tally` of the mode's `width`; none
    /// before it counted one.
    pub(crate) fn count(&self, width: usize, player_slot: PlayerSlot, tally: usize) -> i64 {
        debug_assert!(tally < width, "a tally of the mode's");
        let at = player_slot.index() * width + tally;
        self.counts.get(at).copied().unwrap_or(0)
    }

    /// Adds one to the count of player `player_slot` of the tally at `tally` of the mode's
    /// `width`, up to the most an `i64` holds.
    fn add(&mut self, width: usize, player_slot: PlayerSlot, tally: usize) {
        debug_assert!(tally < width, "a tally of the mode's");
        let at = player_slot.index() * width + tally;
        if at >= self.counts.len() {
            self.counts.resize((player_slot.index() + 1) * width, 0);
        }
        self.counts[at] = self.counts[at].saturating_add(1);
    }

    /// Whether the end shows the score of player `player_slot`.
    pub(crate) fn shows(&self, player_slot: PlayerSlot) -> bool {
        !self.hidden.contains(&player_slot)
    }

    /// Sets whether the end shows the score of player `player_slot`.
    pub(crate) fn set_shown(&mut self, player_slot: PlayerSlot, shown: bool) {
        if shown {
            self.hidden.remove(&player_slot);
        } else {
            self.hidden.insert(player_slot);
        }
    }

    /// Sets whether `tally` counts, its counts so far kept.
    pub(crate) fn set_counting(&mut self, tally: TallyId, counting: bool) {
        if counting {
            self.paused.remove(&tally);
        } else {
            self.paused.insert(tally);
        }
    }

    /// Counts the tick's units production made, each to its owner's tallies of made units whose
    /// filter selects its tags, and the tick's deaths a unit dealt: each to its victim's owner's
    /// tallies of losses, and to its killer's owner's tallies of kills where the killer regards
    /// the fallen as an enemy and they are of two players; none of a paused tally
    /// (04-capabilities/games.md, Made at production's end; 04-capabilities/games.md, Lost and
    /// killed need a killer; 04-capabilities/games.md, A mode pauses a tally).
    pub(crate) fn count_tick(world: &mut World, mut counted: Local<'_, Vec<Counted>>) {
        counted.clear();
        Self::counted(world, &mut counted);
        if counted.is_empty() {
            return;
        }
        let width = world.resource::<TallyBook>().len();
        let mut tallies = world.resource_mut::<Self>();
        for &Counted { player_slot, tally } in &*counted {
            if !tallies.paused.contains(&TallyId::at(tally)) {
                tallies.add(width, player_slot, tally);
            }
        }
    }

    /// Fills `counted` with what the tick counts.
    fn counted(world: &World, counted: &mut Vec<Counted>) {
        let book = world.resource::<TallyBook>();
        let index = world.resource::<EntityIndex>();
        let now = world.resource::<SimTick>().start();
        let made = world.get_resource::<MadeUnits>();
        for &id in made.map_or(&[][..], |made| made.of(now)) {
            let Some(unit) = index.get(id).map(|entity| world.entity(entity)) else {
                continue;
            };
            let (Some(owner), Some(tags)) = (unit.get::<Owner>(), unit.get::<UnitTags>()) else {
                continue;
            };
            for (tally, spec) in book.iter().enumerate() {
                if let Counts::Made(filters) = &spec.counts
                    && filters.selects_tags(tags.tags)
                {
                    counted.push(Counted {
                        player_slot: owner.player_slot(),
                        tally,
                    });
                }
            }
        }
        let Some(deaths) = world
            .get_resource::<Deaths>()
            .filter(|deaths| deaths.tick() == now)
        else {
            return;
        };
        let relations = world
            .match_entity()
            .and_then(|entity| world.get::<Relations>(entity));
        for death in deaths {
            let (Some(lost_by), Some(killer)) = (death.fallen.owner, death.killer) else {
                continue;
            };
            let killer = index.get(killer).map(|entity| world.entity(entity));
            let killed_by = killer.and_then(|killer| {
                let owner = killer.get::<Owner>()?.player_slot();
                let hostile = relations?.between(*killer.get::<Team>()?, death.fallen.team?)
                    == Relation::Hostile;
                (hostile && owner != lost_by).then_some(owner)
            });
            for (tally, spec) in book.iter().enumerate() {
                let player_slot = match &spec.counts {
                    Counts::Lost(filters) if filters.selects_tags(death.fallen.tags) => lost_by,
                    Counts::Killed(filters) if filters.selects_tags(death.fallen.tags) => {
                        let Some(killed_by) = killed_by else {
                            continue;
                        };
                        killed_by
                    }
                    Counts::Made(_)
                    | Counts::Lost(_)
                    | Counts::Killed(_)
                    | Counts::Earned { .. } => {
                        continue;
                    }
                };
                counted.push(Counted { player_slot, tally });
            }
        }
    }
}

impl SimResource for Tallies {
    const NAME: &'static str = "mode.tallies";

    // Whole rows of the mode's tallies, a row at most of each player of the match, and no count
    // below none; each paused tally one of the mode's, and each hidden player of the match.
    fn check(&self, world: &World) -> bool {
        let width = world.get_resource::<TallyBook>().map_or(0, TallyBook::len);
        let players = world
            .resource::<MatchNames>()
            .teams()
            .map_or(0, Teams::players);
        let players = usize::try_from(players).expect("a player count fits usize");
        let rest = self.counts.len().checked_rem(width);
        self.counts.len() <= players * width
            && rest.is_none_or(|rest| rest == 0)
            && self.counts.iter().all(|&count| count >= 0)
            && self.paused.iter().all(|tally| tally.index() < width)
            && self.hidden.iter().all(|player| player.index() < players)
    }
}
