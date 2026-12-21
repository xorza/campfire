use bevy_ecs::world::World;
use campfire_declarations::BookWorld;
use campfire_script::{Effect, EffectKind, Frame};
use campfire_sim::{SimWorld, StableId};
use campfire_units::TagBook;
use campfire_values::{Tag, UnitType};

use crate::priority_set_id::PrioritySetId;
use crate::priority_sets::PrioritySets;
use crate::target_priorities::TargetPriorities;

/// A change to the sets of target priorities, or to the set a unit ranks by, that the mode's
/// script queued (04-capabilities/control.md, A unit may rank its targets by a set of priorities).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PriorityEffect {
    /// The priority of the units of `unit_type` in the set `set`.
    Type {
        set: PrioritySetId,
        unit_type: UnitType,
        priority: i64,
    },
    /// The priority of the units of each type whose own tags hold `tag`, in the set `set`, as
    /// Zero Hour's `ScriptEngine::setPriorityKind` sets each template of the kind.
    Tag {
        set: PrioritySetId,
        tag: Tag,
        priority: i64,
    },
    /// The priority of the units of each type the set `set` names none of.
    Default { set: PrioritySetId, priority: i64 },
    /// The set the unit of `unit` ranks its targets by; nothing for an id of no unit.
    Give { unit: StableId, set: PrioritySetId },
}

impl Effect for PriorityEffect {
    const KIND: EffectKind = EffectKind::Change;

    fn apply(self, world: &mut World, _: &mut Frame) {
        match self {
            Self::Type {
                set,
                unit_type,
                priority,
            } => {
                let mut sets = world.resource_mut::<PrioritySets>();
                sets.set_type(set, unit_type, priority);
            }
            Self::Tag { set, tag, priority } => world.with_book(|world, book: &TagBook| {
                let mut sets = world.resource_mut::<PrioritySets>();
                for (at, tags) in book.type_tags().iter().enumerate() {
                    if tags.contains(tag) {
                        let at = u16::try_from(at).expect("a unit type's index fits u16");
                        sets.set_type(set, UnitType::new(at), priority);
                    }
                }
            }),
            Self::Default { set, priority } => {
                world
                    .resource_mut::<PrioritySets>()
                    .set_default(set, priority);
            }
            Self::Give { unit, set } => {
                if let Some(entity) = world.entity_of(unit) {
                    world.entity_mut(entity).insert(TargetPriorities(set));
                }
            }
        }
    }
}
