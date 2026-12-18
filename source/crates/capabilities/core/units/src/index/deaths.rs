use std::ops::Range;

use bevy_ecs::resource::Resource;
use bevy_ecs::world::EntityRef;
use campfire_common::{PlayerSlot, Tick};
use campfire_declarations::{Report, Role};
use campfire_math::Num;
use campfire_sim::StableId;
use campfire_values::{DeathKind, TagSet, Team, UnitTags};

use crate::kind::avatar::Avatar;
use crate::kind::owner::Owner;

/// The units that died in the tick `tick`, in the order they died, each with its team, its owner,
/// its killer and the units that assisted: what the mode receives in `on_unit_death`, and what the
/// server logs. Not state: it empties before each tick's damage, and the Mode stage of the same
/// tick reads it. Every unit it names exists until the end of its tick, as the dead despawn only
/// in the Vision stage, after the Mode stage; after that, only this record names them. A match
/// that ended runs no damage, so the record keeps its last tick's deaths.
#[derive(Resource, Debug, Default)]
pub struct Deaths {
    tick: Tick,
    entries: Vec<Death>,
    /// Each death's assisters, one run per death.
    assisters: Vec<StableId>,
    /// The deaths the damage pass recorded, by their units, sorted, once `index_killed` ran.
    killed: Vec<Killed>,
}

/// A death the damage pass recorded: its unit, and its place in the record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Killed {
    id: StableId,
    at: usize,
}

#[derive(Debug, Clone)]
struct Death {
    record: DeathRecord,
    assisters: Range<usize>,
}

/// A death to record: the unit that fell, the unit that dealt its last damage, if any, the kind
/// of its death (04-capabilities/combat.md, A death has a kind), and its overkill, the share of
/// its most life the damage that killed it passed its life by, 0 for a death of no damage
/// (04-capabilities/combat.md, A death takes a way of its type).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeathRecord {
    pub fallen: Fallen,
    pub killer: Option<StableId>,
    pub kind: DeathKind,
    pub overkill: Num,
}

/// A unit that died, as it was when it died: its team, the player who owned it, if any, whether
/// it was that player's avatar, and its tags, which a death rewrites and a despawn takes, so a
/// reward reads what the victim was (04-capabilities/combat.md, A death records its victim).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fallen {
    pub id: StableId,
    pub team: Option<Team>,
    pub owner: Option<PlayerSlot>,
    pub avatar: bool,
    pub tags: TagSet,
}

impl Fallen {
    /// `unit` as it is, which dies.
    pub fn of(unit: EntityRef<'_>) -> Self {
        Self {
            id: *unit.get::<StableId>().expect("a unit has an id"),
            team: unit.get::<Team>().copied(),
            owner: unit.get::<Owner>().map(|owner| owner.player_slot()),
            avatar: unit.contains::<Avatar>(),
            tags: unit
                .get::<UnitTags>()
                .map_or(TagSet::NONE, |tags| tags.tags),
        }
    }
}

/// A death as `Deaths` gives it.
#[derive(Debug, Clone, Copy)]
pub struct DeathView<'a> {
    pub fallen: Fallen,
    pub killer: Option<StableId>,
    pub kind: DeathKind,
    pub overkill: Num,
    pub assisters: &'a [StableId],
}

impl Deaths {
    /// Empties the record for the deaths of `tick`.
    pub fn clear(&mut self, tick: Tick) {
        self.tick = tick;
        self.entries.clear();
        self.assisters.clear();
        self.killed.clear();
    }

    /// Records `record`'s death, with `assisters`: the death's place in the record.
    pub fn push(
        &mut self,
        record: DeathRecord,
        assisters: impl IntoIterator<Item = StableId>,
    ) -> usize {
        let start = self.assisters.len();
        self.assisters.extend(assisters);
        self.entries.push(Death {
            record,
            assisters: start..self.assisters.len(),
        });
        self.entries.len() - 1
    }

    /// The death at `at` in the record.
    pub fn get(&self, at: usize) -> DeathView<'_> {
        let Death { record, assisters } = &self.entries[at];
        DeathView {
            fallen: record.fallen,
            killer: record.killer,
            kind: record.kind,
            overkill: record.overkill,
            assisters: &self.assisters[assisters.clone()],
        }
    }

    /// Sorts the units of the deaths recorded so far, the damage pass's kills, for `killed` to
    /// find them: once a tick, before the deaths with no killer join the record.
    pub fn index_killed(&mut self) {
        debug_assert!(self.killed.is_empty(), "the kills are indexed once a tick");
        let entries = self.entries.iter().enumerate();
        let killed = entries.map(|(at, death)| Killed {
            id: death.record.fallen.id,
            at,
        });
        self.killed.extend(killed);
        self.killed.sort_unstable();
    }

    /// The death of `id` the damage pass recorded this tick, as `index_killed` sorted the kills;
    /// none of a unit it did not kill.
    pub fn killing(&self, id: StableId) -> Option<DeathView<'_>> {
        let at = self.killed.binary_search_by_key(&id, |killed| killed.id);
        at.ok().map(|at| self.get(self.killed[at].at))
    }

    /// The tick whose deaths the record holds.
    pub const fn tick(&self) -> Tick {
        self.tick
    }

    pub const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The deaths, in the order the units died.
    pub const fn iter(&self) -> DeathViews<'_> {
        DeathViews {
            deaths: self,
            at: 0..self.entries.len(),
        }
    }
}

impl<'a> IntoIterator for &'a Deaths {
    type Item = DeathView<'a>;
    type IntoIter = DeathViews<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// The deaths of a record, in the order the units died.
#[derive(Debug, Clone)]
pub struct DeathViews<'a> {
    deaths: &'a Deaths,
    at: Range<usize>,
}

impl<'a> Iterator for DeathViews<'a> {
    type Item = DeathView<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let deaths = self.deaths;
        Some(deaths.get(self.at.next()?))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.at.size_hint()
    }
}

impl ExactSizeIterator for DeathViews<'_> {}

impl Report for Deaths {
    fn installed(_: &Role) -> Option<Self> {
        Some(Self::default())
    }
}

#[cfg(test)]
mod tests {
    use std::array;

    use campfire_sim::IdAllocator;

    use super::*;

    #[test]
    fn the_damage_passs_kills_are_found_and_a_later_death_is_not() {
        let mut ids = IdAllocator::default();
        let units: [StableId; 10] = array::from_fn(|_| ids.allocate());
        let unit = |at: usize| units[at];
        let fallen = |at: usize| Fallen {
            id: unit(at),
            team: None,
            owner: None,
            avatar: false,
            tags: TagSet::NONE,
        };
        let record = |at: usize| DeathRecord {
            fallen: fallen(at),
            killer: None,
            kind: DeathKind::FIRST,
            overkill: Num::int(i64::try_from(at).unwrap()),
        };
        let mut deaths = Deaths::default();
        deaths.clear(Tick::new(1));
        // Killed out of id order: 5, 2, 9.
        for id in [5, 2, 9] {
            deaths.push(record(id), []);
        }
        deaths.index_killed();
        deaths.push(record(7), []);
        // Each kill found with its own record, its overkill its unit's place.
        let found = [1, 2, 5, 7, 9].map(|id| deaths.killing(unit(id)).map(|view| view.overkill));
        let overkill = |at| Some(Num::int(at));
        assert_eq!(found, [None, overkill(2), overkill(5), None, overkill(9)]);
        // Four deaths, the order they came in, by a loop over the record as by `iter`.
        let order = |views: DeathViews<'_>| views.map(|view| view.fallen.id).collect::<Vec<_>>();
        assert_eq!(deaths.iter().len(), 4);
        assert_eq!(order((&deaths).into_iter()), [5, 2, 9, 7].map(unit));
        assert_eq!(order(deaths.iter()), [5, 2, 9, 7].map(unit));
        deaths.clear(Tick::new(2));
        deaths.index_killed();
        assert!(deaths.killing(unit(5)).is_none());
    }
}
