use bevy_ecs::change_detection::{DetectChanges, Ref};
use bevy_ecs::entity::Entity;
use bevy_ecs::query::Has;
use bevy_ecs::system::{Local, Query, Res, ResMut};
use campfire_common::PlayerSlot;
use campfire_declarations::ById;
use campfire_players::PlayerRows;
use campfire_sim::StableId;
use campfire_units::{Dead, Life, Owner};
use campfire_values::{ModifierId, Rank, TagSet, UnitTags, UnitType};

use crate::grants::{Grant, GrantFrom, Grants, Wanted};
use crate::lifetime::Hold;
use crate::modifiers::Modifiers;
use crate::player_grants::Revisits;
use crate::player_modifiers::PlayerModifiers;
use crate::type_upgrades::{TypeUpgrades, UpgradeLasts};

/// The grants of the modifiers each unit holds by its type's upgrades: each entry's modifier
/// while its player's modifiers and its own, each counted by its sources, meet the entry, or for
/// good from the first time they do for an entry that stays, from no source, at rank 1, while
/// the unit lives (04-capabilities/stats.md, A unit type takes modifiers by upgrades;
/// 04-capabilities/stats.md, An upgrade may stay).
#[derive(Debug)]
pub(crate) struct UpgradeGrants;

/// The parts of a unit its type's upgrades read.
type UpgradedUnit = (
    Entity,
    &'static StableId,
    Ref<'static, UnitType>,
    Option<Ref<'static, Owner>>,
    Option<Ref<'static, UnitTags>>,
    Ref<'static, Modifiers>,
    Option<Ref<'static, Life>>,
    Has<Dead>,
);

impl UpgradeGrants {
    /// Pushes the grants of each unit's upgrades: each entry of its type that its player's
    /// modifiers and its own, those no player's or upgrade's hold gives it, and its life meet,
    /// while it lives, and none of each other it holds by an upgrade while met; one that stays it
    /// holds already is kept, met or not. What a unit wants follows from its type, its owner, its
    /// tags, its death, its modifiers, its life, its player's modifiers and the book, so a run
    /// visits only the units of which one changed since its last, its life only for a type whose
    /// upgrades read it, unless the book changed, and of those only the units of a type with
    /// upgrades or that hold an upgrade's modifier.
    pub(crate) fn want(
        book: Res<'_, ById<UnitType, TypeUpgrades>>,
        players: PlayerRows<'_, '_, PlayerModifiers>,
        mut revisits: Revisits<'_, '_>,
        mut grants: ResMut<'_, Grants>,
        units: Query<'_, '_, UpgradedUnit>,
        (mut changed, mut again, mut wanted, mut kept): (
            Local<'_, Vec<PlayerSlot>>,
            Local<'_, Vec<Entity>>,
            Local<'_, Vec<ModifierId>>,
            Local<'_, Vec<ModifierId>>,
        ),
        mut wants: Local<'_, Vec<Wanted>>,
    ) {
        revisits.read_into(&mut changed, &mut again);
        let every = book.is_changed();
        for (entity, &id, unit_type, owner, tags, modifiers, life, dead) in &units {
            let upgrades = book.get(*unit_type);
            let visits = every
                || unit_type.is_changed()
                || owner.as_ref().is_some_and(|owner| {
                    owner.is_changed() || changed.contains(&owner.player_slot())
                })
                || tags.as_ref().is_some_and(DetectChanges::is_changed)
                || modifiers.is_changed()
                || (life.as_ref().is_some_and(DetectChanges::is_changed)
                    && upgrades.is_some_and(TypeUpgrades::reads_life))
                || again.binary_search(&entity).is_ok();
            let held = modifiers.iter().filter(|carried| {
                let instance = carried.instance;
                instance.source.is_none() && instance.lifetime.held_by(Hold::Upgrade)
            });
            let held_for_good = |modifier| {
                modifiers
                    .get(modifier, None)
                    .is_some_and(|carried| carried.instance.lifetime.held_by(Hold::Kept))
            };
            if !visits || (upgrades.is_none() && held.clone().next().is_none()) {
                continue;
            }
            wanted.clear();
            kept.clear();
            let player = players.of(owner.as_deref());
            // Its own: what neither its player's hold, from no source or from a giver, nor an
            // upgrade's gives it, as the player's are read from the player, and an upgrade's
            // modifier triggers no upgrade.
            let own = modifiers.iter().filter(|carried| {
                let instance = carried.instance;
                let lifetime = instance.lifetime;
                !lifetime.held_by(Hold::Player)
                    && (instance.source.is_some()
                        || !(lifetime.held_by(Hold::Upgrade) || lifetime.held_by(Hold::Kept)))
            });
            // A unit carries one instance of a modifier from each source, and its player's
            // counts as one more (04-capabilities/stats.md, A trigger may need several sources).
            let sources = |modifier| {
                let from_player = player.is_some_and(|held| held.holds(modifier));
                let carried = own
                    .clone()
                    .filter(|carried| carried.instance.id == modifier);
                u32::from(from_player) + u32::try_from(carried.count()).unwrap()
            };
            let tags = tags.map_or(TagSet::NONE, |tags| tags.tags);
            if !dead {
                let entries = upgrades.into_iter().flat_map(|upgrades| &upgrades.0);
                let life = life.as_deref().copied();
                let met = entries.filter(|entry| entry.met(tags, life, sources));
                for entry in met {
                    match entry.lasts {
                        UpgradeLasts::WhileMet if !wanted.contains(&entry.modifier) => {
                            wanted.push(entry.modifier);
                        }
                        UpgradeLasts::ForGood
                            if !held_for_good(entry.modifier)
                                && !kept.contains(&entry.modifier) =>
                        {
                            kept.push(entry.modifier);
                        }
                        UpgradeLasts::WhileMet | UpgradeLasts::ForGood => {}
                    }
                }
            }
            wanted.sort_unstable();
            let mut run = grants.of(entity, id);
            wants.clear();
            wants.extend(Wanted::each_from(GrantFrom::Nobody, wanted.iter().copied()));
            run.hold_exactly(Hold::Upgrade, &wants, Some(&modifiers));
            for &modifier in &*kept {
                run.push(Grant {
                    modifier,
                    from: GrantFrom::Nobody,
                    hold: Hold::Kept,
                    action: None,
                    rank: Some(Rank::FIRST),
                });
            }
        }
    }
}
