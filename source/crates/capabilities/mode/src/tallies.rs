use bevy_ecs::resource::Resource;
use bevy_ecs::system::Local;
use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_names::{MatchNames, Teams};
use campfire_production::MadeUnits;
use campfire_sim::{EntityIndex, SimResource, SimTick};
use campfire_units::{Deaths, Owner, UnitsWorld};
use campfire_values::{Relation, Relations, Team, UnitTags};
use serde::{Deserialize, Serialize};

use crate::tally_book::{Counts, TallyBook};

/// Each player slot's count of each tally that production's units and the deaths count, by
/// player slot, then by tally, as the server keeps them until the match's end publishes them
/// (04-capabilities/games.md, The tallies are the server's until the end). State: a save keeps it, and the
/// verifier's hash holds it. A tally of gains counts none here, as the player's resources total
/// them.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Tallies(Vec<i64>);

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
        self.0.get(at).copied().unwrap_or(0)
    }

    /// Adds one to the count of player `player_slot` of the tally at `tally` of the mode's
    /// `width`, up to the most an `i64` holds.
    fn add(&mut self, width: usize, player_slot: PlayerSlot, tally: usize) {
        debug_assert!(tally < width, "a tally of the mode's");
        let at = player_slot.index() * width + tally;
        if at >= self.0.len() {
            self.0.resize((player_slot.index() + 1) * width, 0);
        }
        self.0[at] = self.0[at].saturating_add(1);
    }

    /// Counts the tick's units production made, each to its owner's tallies of made units whose
    /// filter selects its tags, and the tick's deaths a unit dealt: each to its victim's owner's
    /// tallies of losses, and to its killer's owner's tallies of kills where the two are hostile
    /// and of two players (04-capabilities/games.md, Made at production's end; 04-capabilities/games.md, Lost and
    /// killed need a killer).
    pub(crate) fn count_tick(world: &mut World, mut counted: Local<'_, Vec<Counted>>) {
        counted.clear();
        Self::counted(world, &mut counted);
        if counted.is_empty() {
            return;
        }
        let width = world.resource::<TallyBook>().len();
        let mut tallies = world.resource_mut::<Self>();
        for &Counted { player_slot, tally } in &*counted {
            tallies.add(width, player_slot, tally);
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
                let hostile = relations?.between(death.fallen.team?, *killer.get::<Team>()?)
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
    // below none.
    fn check(&self, world: &World) -> bool {
        let width = world.get_resource::<TallyBook>().map_or(0, TallyBook::len);
        let players = world
            .resource::<MatchNames>()
            .teams()
            .map_or(0, Teams::players);
        let most = usize::try_from(players).map_or(0, |players| players * width);
        self.0.len() <= most
            && self.0.len().checked_rem(width).is_none_or(|rest| rest == 0)
            && self.0.iter().all(|&count| count >= 0)
    }
}
