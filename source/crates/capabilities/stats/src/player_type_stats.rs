use bevy_ecs::system::{Res, SystemParam};
use campfire_math::Num;
use campfire_players::PlayerRows;
use campfire_units::Owner;
use campfire_values::{EngineStat, Rank, Relation, TagSet};

use crate::modifier_book::ModifierBook;
use crate::modifier_spec::SpecNumber;
use crate::param_book::ParamBook;
use crate::player_given::PlayerGiven;
use crate::player_modifiers::PlayerModifiers;
use crate::stat_book::StatBook;
use crate::stat_totals::StatTotals;

/// What a player's modifiers give a unit of the player of some tags, as one its player makes
/// would hold them before its type's own: each modifier the player holds, or holds from its
/// units, that the modifier's `affects` selects, at rank 1 and from no source, as the player
/// grants hold them (04-capabilities/stats.md, A unit's modifier may give its player one).
#[derive(SystemParam, Debug)]
pub struct PlayerTypeStats<'w, 's> {
    players: PlayerRows<'w, 's, PlayerModifiers>,
    given: Option<Res<'w, PlayerGiven>>,
    book: Option<Res<'w, ModifierBook>>,
    params: Option<Res<'w, ParamBook>>,
    stats: Option<Res<'w, StatBook>>,
}

impl PlayerTypeStats<'_, '_> {
    /// The value of engine stat `stat` that the modifiers of the player of `owner` give a unit
    /// of `tags`, from a base of 0, within the stat's rule; none for a unit of no player, and in a
    /// match whose mode declares no `stat`.
    pub fn engine(&self, owner: Option<&Owner>, stat: EngineStat, tags: TagSet) -> Option<Num> {
        let owner = owner?;
        let (book, params, stats) = (
            self.book.as_deref()?,
            self.params.as_deref()?,
            self.stats.as_deref()?,
        );
        let id = stats.engine_id(stat)?;
        let held = self.players.of(Some(owner)).into_iter();
        let held = held.flat_map(PlayerModifiers::iter);
        let given = self.given.as_deref().into_iter();
        let given =
            given.flat_map(|given| given.of(owner.player_slot()).map(|given| given.modifier));
        let mut totals = StatTotals::base(0);
        for modifier in held.chain(given) {
            let spec = &book.get(modifier).spec;
            let selects = spec.affects;
            if !selects.is_none_or(|filter| filter.selects(Relation::Friendly, tags)) {
                continue;
            }
            for change in spec.stats.iter().filter(|change| change.stat == id) {
                let value = match &change.value {
                    SpecNumber::Value(value) => *value,
                    SpecNumber::Param(place) => {
                        let read = params.modifier_param(modifier, None, Rank::FIRST, *place, None);
                        read.value
                    }
                };
                totals.change(change.op, i128::from(value.to_bits()));
            }
        }
        Some(stats.value(id, totals))
    }
}
