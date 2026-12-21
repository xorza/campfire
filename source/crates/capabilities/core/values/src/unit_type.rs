#[cfg(feature = "ecs")]
use bevy_ecs::component::Component;
use serde::{Deserialize, Serialize};

use crate::name_kind::{Article, NameKind, NameScope, Named};
use crate::names::NameId;
use crate::type_scope::TypeScope;
#[cfg(feature = "ecs")]
use crate::unit_tags::UnitTags;

/// A unit's type, by its place in the match's unit types. Its tags, which it requires, come with
/// it on every path, a spawn, a restore and a client's replication, as the hook `units` gives it
/// on insert writes them.
#[cfg_attr(feature = "ecs", derive(Component))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ecs", component(immutable))]
#[cfg_attr(feature = "ecs", require(UnitTags))]
#[serde(transparent)]
pub struct UnitType(u16);

impl UnitType {
    pub const fn new(index: u16) -> Self {
        Self(index)
    }
}

impl NameId for UnitType {
    type Scope = TypeScope;
    const LIMIT: usize = 1 << u16::BITS;

    fn at(index: usize) -> Self {
        Self(u16::try_from(index).expect("unit types fit u16"))
    }

    fn index(self) -> usize {
        usize::from(self.0)
    }
}

impl Named for UnitType {
    const NAMES: NameKind = NameKind::new("unit type", Article::A, NameScope::Match);
}

#[cfg(feature = "ecs")]
mod ecs {
    use bevy_ecs::entity::Entity;
    use bevy_ecs::world::World;
    use campfire_sim::{OnAny, SimComponent};
    use campfire_states::{Replication, SentOnce};
    use campfire_visibility::DataKind;

    use crate::unit_type::UnitType;

    impl SimComponent for UnitType {
        const NAME: &'static str = "units.unit_type";
        type Host = OnAny;

        // `units` declares its host, a unit, and checks it against the match's types and states.
        fn check(&self, _: &World, _: Entity) -> bool {
            true
        }
    }

    impl Replication for UnitType {
        const KIND: DataKind = DataKind::Unit;
        type Sending = SentOnce;
    }
}
