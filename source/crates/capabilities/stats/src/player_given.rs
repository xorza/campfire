use bevy_ecs::query::Has;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::Query;
use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_declarations::Cache;
use campfire_sim::StableId;
use campfire_units::{Dead, Owner};
use campfire_values::ModifierId;

use crate::modifier_book::ModifierBook;
use crate::modifier_carriers::ModifierCarriers;
use crate::modifier_data::HeldSources;
use crate::modifiers::Modifiers;

/// The player modifiers each player holds from its units: each modifier's `player` that a living
/// unit of the player carries an instance of, from each such carrier, or from the lowest alone of
/// a given modifier of `held_sources = "one"`, by player, then modifier, then carrier
/// (04-capabilities/stats.md, A unit's modifier may give its player one). A cache of the units'
/// modifiers, kept by the player grants, which visit the units of each player whose given
/// modifiers changed.
#[derive(Resource, Debug, Default)]
pub(crate) struct PlayerGiven {
    given: Vec<Given>,
    scratch: Vec<Given>,
}

/// A player modifier a player holds from one of its units, its giver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Given {
    player: PlayerSlot,
    modifier: ModifierId,
    giver: StableId,
}

/// A modifier a player's units hold from a giver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GivenModifier {
    pub(crate) modifier: ModifierId,
    pub(crate) giver: StableId,
}

impl Cache for PlayerGiven {
    fn installed(_: &World) -> Option<Self> {
        Some(Self::default())
    }

    fn clear(&mut self) {
        self.given.clear();
    }
}

impl PlayerGiven {
    /// Reads again what the givers of `carriers` give their players, of `book`, through `units`,
    /// and adds to `changed` each player whose given modifiers differ from the last read's.
    pub(crate) fn read(
        &mut self,
        book: &ModifierBook,
        carriers: &ModifierCarriers,
        units: &Query<'_, '_, (&StableId, Option<&Owner>, &Modifiers, Has<Dead>)>,
        changed: &mut Vec<PlayerSlot>,
    ) {
        self.scratch.clear();
        for entity in carriers.givers() {
            let Ok((&giver, Some(owner), modifiers, false)) = units.get(entity) else {
                continue;
            };
            let player = owner.player_slot();
            let given = modifiers
                .iter()
                .filter_map(|carried| book.get(carried.instance.id).spec.player);
            self.scratch.extend(given.map(|modifier| Given {
                player,
                modifier,
                giver,
            }));
        }
        self.scratch.sort_unstable();
        self.scratch.dedup();
        // The sort puts a player's lowest giver of a modifier first.
        self.scratch.dedup_by(|later, first| {
            later.player == first.player
                && later.modifier == first.modifier
                && book.get(later.modifier).spec.held_sources == HeldSources::One
        });
        let (mut old, mut new) = (self.given.iter().peekable(), self.scratch.iter().peekable());
        loop {
            let differs = match (old.peek(), new.peek()) {
                (None, None) => break,
                (Some(&&was), Some(&&is)) if was == is => {
                    old.next();
                    new.next();
                    continue;
                }
                (Some(&&was), Some(&&is)) if was < is => old.next().map(|_| was.player),
                (_, Some(&&is)) => new.next().map(|_| is.player),
                (Some(&&was), None) => old.next().map(|_| was.player),
            };
            changed.extend(differs);
        }
        changed.sort_unstable();
        changed.dedup();
        std::mem::swap(&mut self.given, &mut self.scratch);
    }

    /// The player modifiers `player` holds from its units, by modifier, then giver.
    pub(crate) fn of(&self, player: PlayerSlot) -> impl Iterator<Item = GivenModifier> + '_ {
        let from = self.given.partition_point(|given| given.player < player);
        self.given[from..]
            .iter()
            .take_while(move |given| given.player == player)
            .map(|given| GivenModifier {
                modifier: given.modifier,
                giver: given.giver,
            })
    }
}
