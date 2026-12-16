use bevy_ecs::change_detection::{DetectChanges, Ref};
use bevy_ecs::entity::Entity;
use bevy_ecs::query::Has;
use bevy_ecs::system::{Local, Query, Res, ResMut, SystemParam};
use campfire_common::PlayerSlot;
use campfire_players::{Player, PlayerRows};
use campfire_sim::{Removals, StableId};
use campfire_units::{Dead, Owner};
use campfire_values::{Relation, TagSet, UnitTags};

use crate::grants::{GrantFrom, Grants, Wanted};
use crate::lifetime::Hold;
use crate::modifier_book::ModifierBook;
use crate::modifier_carriers::ModifierCarriers;
use crate::modifiers::Modifiers;
use crate::player_given::PlayerGiven;
use crate::player_modifiers::PlayerModifiers;

/// The grants of the modifiers each unit holds from its player: each modifier its player holds,
/// from no source, and each it holds from its units, from each giver, that the modifier's
/// `affects` selects, at rank 1, while the unit lives.
#[derive(Debug)]
pub(crate) struct PlayerGrants;

/// What a run of the grants visits again though no part of its unit changed: the units of the
/// players whose modifiers changed, and those that lost their owner, or came back to life, since
/// the last run.
#[derive(SystemParam, Debug)]
pub(crate) struct Revisits<'w, 's> {
    players: Query<'w, 's, (&'static Player, Ref<'static, PlayerModifiers>)>,
    unowned: Removals<'w, 's, Owner>,
    revived: Removals<'w, 's, Dead>,
}

/// The modifiers each player holds from its units, and what reading them again reads: the
/// units that carry a modifier that gives its player one, and their parts.
#[derive(SystemParam, Debug)]
pub(crate) struct Givers<'w, 's> {
    carriers: Res<'w, ModifierCarriers>,
    units: Query<
        'w,
        's,
        (
            &'static StableId,
            Option<&'static Owner>,
            &'static Modifiers,
            Has<Dead>,
        ),
    >,
    given: ResMut<'w, PlayerGiven>,
}

impl Revisits<'_, '_> {
    /// Fills `changed` with the players whose modifiers changed, and `again`, by entity, with
    /// the units that lost their owner or came back to life, since this reader's last run.
    pub(crate) fn read_into(&mut self, changed: &mut Vec<PlayerSlot>, again: &mut Vec<Entity>) {
        changed.clear();
        changed.extend(
            self.players
                .iter()
                .filter(|(_, held)| held.is_changed())
                .map(|(player, _)| player.player_slot()),
        );
        again.clear();
        again.extend(self.unowned.read().chain(self.revived.read()));
        again.sort_unstable();
    }
}

/// The parts of a unit its player's grants read.
type PlayerUnit = (
    Entity,
    &'static StableId,
    Option<Ref<'static, Owner>>,
    Option<Ref<'static, UnitTags>>,
    Ref<'static, Modifiers>,
    Has<Dead>,
);

impl PlayerGrants {
    /// Pushes the grants of each unit's player modifiers: each one its player holds, or holds from
    /// its units, that its `affects` selects, at rank 1, while the unit lives, and none of each other it holds by its
    /// player. What a unit wants follows from its owner, its tags, its death, its modifiers, its
    /// player's modifiers and the book, so a run visits only the units of which one changed since
    /// its last, unless the book changed.
    pub(crate) fn want(
        book: Res<'_, ModifierBook>,
        players: PlayerRows<'_, '_, PlayerModifiers>,
        (mut revisits, givers): (Revisits<'_, '_>, Givers<'_, '_>),
        mut grants: ResMut<'_, Grants>,
        units: Query<'_, '_, PlayerUnit>,
        (mut changed, mut again, mut wanted): (
            Local<'_, Vec<PlayerSlot>>,
            Local<'_, Vec<Entity>>,
            Local<'_, Vec<Wanted>>,
        ),
    ) {
        revisits.read_into(&mut changed, &mut again);
        let Givers {
            carriers,
            units: carrying,
            mut given,
        } = givers;
        given.read(&book, &carriers, &carrying, &mut changed);
        let every = book.is_changed();
        for (entity, &id, owner, tags, modifiers, dead) in &units {
            let visits = every
                || owner.as_ref().is_some_and(|owner| {
                    owner.is_changed() || changed.contains(&owner.player_slot())
                })
                || tags.as_ref().is_some_and(DetectChanges::is_changed)
                || modifiers.is_changed()
                || again.binary_search(&entity).is_ok();
            if !visits {
                continue;
            }
            wanted.clear();
            if !dead && let Some(owner) = owner.as_deref() {
                let tags = tags.map_or_else(TagSet::default, |tags| tags.tags);
                let held = players
                    .of(Some(owner))
                    .into_iter()
                    .flat_map(PlayerModifiers::iter);
                let given = given.of(owner.player_slot()).map(|given| Wanted {
                    modifier: given.modifier,
                    from: GrantFrom::Unit(given.giver),
                });
                let wants = Wanted::each_from(GrantFrom::Nobody, held).chain(given);
                wanted.extend(wants.filter(|want| {
                    let affects = book.get(want.modifier).spec.affects;
                    affects.is_none_or(|filter| filter.selects(Relation::Friendly, tags))
                }));
            }
            wanted.sort_unstable();
            wanted.dedup();
            grants
                .of(entity, id)
                .hold_exactly(Hold::Player, &wanted, Some(&modifiers));
        }
    }
}
