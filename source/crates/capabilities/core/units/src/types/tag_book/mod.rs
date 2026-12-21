use std::iter;
use std::sync::Arc;

use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::resource::Resource;
use bevy_ecs::world::DeferredWorld;
use campfire_declarations::Book;
use campfire_values::{NameId, Tag, TagProperties, TagSet, UnitTags, UnitType};

use crate::kind::avatar::Avatar;
use crate::types::tag_book::tag_effect::TagEffect;

pub(crate) mod tag_effect;

/// What each tag of a match does, and each unit type's own tags. Package data, not state.
#[derive(Resource, Debug, Default)]
#[component(immutable)]
pub struct TagBook {
    /// By tag.
    properties: Vec<TagProperties>,
    /// The tags each tag makes its unit immune to, by tag.
    immune: Vec<TagSet>,
    /// The tags that make their unit immune to some: a modifier that grants one is never
    /// suppressed, so no order of modifiers changes what is.
    granting: TagSet,
    /// Each unit type's own tags, by type.
    type_tags: Arc<[TagSet]>,
    /// How many of the first tags are the engine's.
    engine_count: usize,
}

impl TagBook {
    /// The hook that gives a unit its type's tags as its type is inserted, from the tag book, none
    /// in a world with none, as a copy of a match's state; and marks it an `Avatar` exactly when
    /// they hold `avatar`. Its modifiers' grants join them as stats derive them. A type the match
    /// did not load has no tags, and the restore check refuses it.
    pub(crate) fn give_tags(mut world: DeferredWorld<'_>, context: HookContext) {
        let entity = context.entity;
        let unit_type = *world
            .get::<UnitType>(entity)
            .expect("the hook's own component");
        let book = world.get_resource::<Self>();
        let tags = book.map_or_else(UnitTags::default, |book| {
            book.unit_tags(unit_type, iter::empty())
        });
        let avatar = book.is_some_and(|book| book.is_avatar(unit_type));
        *world
            .get_mut::<UnitTags>(entity)
            .expect("a unit type requires its tags") = tags;
        let marked = world.entity(entity).contains::<Avatar>();
        if avatar && !marked {
            world.commands().entity(entity).insert(Avatar);
        } else if !avatar && marked {
            world.commands().entity(entity).remove::<Avatar>();
        }
    }

    /// The book of `tags`, each tag's properties and immunities by its index, the first
    /// `engine_count` the engine's, and of each unit type's own tags.
    pub fn new(
        engine_count: usize,
        tags: impl IntoIterator<Item = (TagProperties, TagSet)>,
        types: impl IntoIterator<Item = (UnitType, TagSet)>,
    ) -> Self {
        let mut book = Self {
            engine_count,
            ..Self::default()
        };
        for (properties, immune) in tags {
            if immune != TagSet::NONE {
                let at = book.properties.len();
                let tag = Tag::new(u16::try_from(at).expect("tags fit u16"));
                book.granting = book.granting.with(tag);
            }
            book.properties.push(properties);
            book.immune.push(immune);
        }
        let mut type_tags = Vec::new();
        for (unit_type, tags) in types {
            let at = unit_type.index();
            if type_tags.len() <= at {
                type_tags.resize(at + 1, TagSet::NONE);
            }
            type_tags[at] = tags;
        }
        book.type_tags = type_tags.into();
        book
    }

    /// How many of the first tags are the engine's.
    pub(crate) const fn engine_count(&self) -> usize {
        self.engine_count
    }

    /// The own tags of each unit type, by type, as `own` gives one, shared with the book, so a
    /// reader that keeps them across a batch keeps the book's, not a copy.
    pub const fn type_tags(&self) -> &Arc<[TagSet]> {
        &self.type_tags
    }

    /// The own tags of `unit_type`, those of its data and of its sections; none for a type the
    /// book was not given.
    pub fn own(&self, unit_type: UnitType) -> TagSet {
        self.type_tags
            .get(unit_type.index())
            .copied()
            .unwrap_or_default()
    }

    /// Whether a unit of `unit_type` is an avatar: its type's own tags hold `avatar`, which no
    /// modifier grants or suppresses.
    pub fn is_avatar(&self, unit_type: UnitType) -> bool {
        self.own(unit_type).contains(Avatar::TAG.tag())
    }

    /// The tags of a unit of `unit_type` whose modifiers grant `granted`, each set one held
    /// instance's: first the immunities of its type and of the modifiers that grant one, then
    /// every set they do not suppress.
    pub fn unit_tags(
        &self,
        unit_type: UnitType,
        granted: impl Iterator<Item = TagSet> + Clone,
    ) -> UnitTags {
        let own = self.own(unit_type);
        let granting = granted.clone().filter(|tags| tags.meets(self.granting));
        let immune = granting
            .fold(own, TagSet::union)
            .iter()
            .filter_map(|tag| self.immune.get(tag.index()))
            .fold(TagSet::NONE, |immune, &of| immune.union(of));
        let takes_effect = TagEffect::new(self.granting, immune);
        let tags = granted
            .filter(|&tags| takes_effect.takes(tags))
            .fold(own, TagSet::union);
        let properties = tags
            .iter()
            .filter_map(|tag| self.properties.get(tag.index()))
            .fold(TagProperties::default(), |properties, &of| {
                properties.union(of)
            });
        UnitTags {
            tags,
            properties,
            immune,
        }
    }

    /// The tags that make their unit immune to some.
    pub const fn granting(&self) -> TagSet {
        self.granting
    }
}

impl Book for TagBook {
    const SCRIPTS_ONLY: bool = false;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::types::tag_book::TagBook;

    impl TagBook {
        /// Whether it holds no tag, as before a match's unit types seal.
        pub(crate) const fn is_empty(&self) -> bool {
            self.properties.is_empty()
        }
    }
}
