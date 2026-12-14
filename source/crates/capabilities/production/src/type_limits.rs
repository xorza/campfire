use std::num::NonZeroU32;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::DeclaredName;
use campfire_players::MatchEntity;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnChange};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::limit_book::{LimitBook, LimitKey};
use crate::mode_limits_data::LimitData;

/// The most units of each key of the mode's `[limits]` a player holds, none for no limit, by
/// key, as the session's picks set the keys of an option, on the match's entity: every client
/// reads it, as none holds the picks (04-capabilities/production.md, A type may be limited). State,
/// sent to every client.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TypeLimits(Vec<Option<NonZeroU32>>);

impl TypeLimits {
    /// The limits of `book`'s keys: a count's own, and an option's the value `picked` gives its
    /// option, 0 for none.
    pub fn of(book: &LimitBook, picked: impl Fn(&DeclaredName) -> u32) -> Self {
        let most = |limit: &LimitData| match limit {
            &LimitData::Count(count) => Some(count),
            LimitData::Option(option) => NonZeroU32::new(picked(option)),
        };
        Self(book.keys().iter().map(most).collect())
    }

    /// The most units of `key` a player holds, none for no limit.
    pub(crate) fn most(&self, key: LimitKey) -> Option<NonZeroU32> {
        self.0[key.index()]
    }
}

impl SimComponent for TypeLimits {
    const NAME: &'static str = "production.type_limits";
    type Host = MatchEntity;

    // One for each key of the mode's.
    fn check(&self, world: &World, _: Entity) -> bool {
        world
            .get_resource::<LimitBook>()
            .is_some_and(|book| book.keys().len() == self.0.len())
    }
}

impl Replication for TypeLimits {
    const KIND: DataKind = DataKind::Match;
    type Sending = SentOnChange;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::num::NonZeroU32;

    use crate::type_limits::TypeLimits;

    impl TypeLimits {
        /// The most units of each key a player holds, none for no limit, by key.
        pub fn most_of_each(&self) -> &[Option<NonZeroU32>] {
            &self.0
        }
    }
}
