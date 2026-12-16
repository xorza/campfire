use bevy_ecs::change_detection::{DetectChanges, Ref};
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::Has;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Local, Query, Res, ResMut};
use campfire_sim::{Removals, StableId};
use campfire_stats::{GrantFrom, Grants, Hold, Modifiers, Wanted};
use campfire_units::Dead;
use campfire_values::{ModifierId, UnitType};

/// A part of a unit whose value alone, by its unit's type, decides the modifiers its unit holds
/// from itself under one hold while it lives, as a shot streak decides its stage's
/// (04-capabilities/stats.md, Passives by one pass).
pub(crate) trait PartHold: Component + Sized {
    /// The hold its modifiers are held by, which no other part pushes.
    const HOLD: Hold;
    /// The book its value reads its modifiers by.
    type Book: Resource;

    /// Pushes the modifiers it wants of `book`, on a unit of `unit_type`, to `wanted`.
    fn wanted(&self, book: &Self::Book, unit_type: UnitType, wanted: &mut Vec<ModifierId>);

    /// Pushes the grants that make each unit hold exactly the modifiers its part wants under the
    /// part's hold, from itself at rank 1, while it lives, and none else. What a unit wants
    /// follows from its part, its death and its modifiers, so a run visits only the units whose
    /// part or modifiers changed or that lived again, as a removed modifier or a revival comes back
    /// at once.
    fn want(
        book: Res<'_, Self::Book>,
        mut grants: ResMut<'_, Grants>,
        units: Query<
            '_,
            '_,
            (
                Entity,
                &StableId,
                Ref<'_, Self>,
                &UnitType,
                Has<Dead>,
                Ref<'_, Modifiers>,
            ),
        >,
        mut revived: Removals<'_, '_, Dead>,
        (mut lived, mut wanted, mut wants): (
            Local<'_, Vec<Entity>>,
            Local<'_, Vec<ModifierId>>,
            Local<'_, Vec<Wanted>>,
        ),
    ) {
        lived.clear();
        lived.extend(revived.read());
        lived.sort_unstable();
        for (entity, &id, part, &unit_type, dead, modifiers) in &units {
            let changed = part.is_changed() || modifiers.is_changed();
            if !(changed || lived.binary_search(&entity).is_ok()) {
                continue;
            }
            wanted.clear();
            if !dead {
                part.wanted(&book, unit_type, &mut wanted);
            }
            wants.clear();
            wants.extend(Wanted::each_from(GrantFrom::Itself, wanted.iter().copied()));
            grants
                .of(entity, id)
                .hold_exactly(Self::HOLD, &wants, Some(&modifiers));
        }
    }
}
