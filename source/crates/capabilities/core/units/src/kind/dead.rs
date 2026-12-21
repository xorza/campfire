use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::lifecycle::Remove;
use bevy_ecs::observer::On;
use bevy_ecs::system::{Query, ResMut};
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_sim::{DueIndex, SimComponent, StableId, TimedProcess};
use campfire_states::{Replication, SentPredicted};
use campfire_values::{EngineTag, TagProperties, TagSet};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::kind::unit_entity::UnitEntity;

/// Marks a unit that died and stays for the mode to respawn. A dead unit takes no orders, does not
/// move and is no target. A timed life waits while its unit is dead, and comes due again as it
/// lives again.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dead;

/// A timed part whose time waits while its unit is dead, and comes due again as it lives.
pub trait DueWhileLiving: TimedProcess + Component {
    /// The tick it comes due at while its unit lives, even one past.
    fn living_due(&self) -> Tick;
}

impl Dead {
    /// The engine tag of a dead unit, which a filter names to select the dead, or to leave them
    /// out, as a shop's buyers do. Every filter that does not name it selects the dead as the
    /// living, and only a shop's buyers meet a dead unit: every query skips them.
    pub const TAG: EngineTag = EngineTag::new(1, "dead", TagProperties::NONE);

    /// `tags`, with `TAG` when `dead`, else without it: a unit's tags as it stands now, which its
    /// derived tags hold once their next refresh ran.
    pub const fn tagged(tags: TagSet, dead: bool) -> TagSet {
        if dead {
            tags.with(Self::TAG.tag())
        } else {
            tags.without(Self::TAG.tag())
        }
    }

    /// Pushes the unit whose `Dead` goes into the index of `T`, at its living due, as it lives
    /// again: an observer of `Dead`'s removal, which runs while the unit is still dead, so `T`'s
    /// `due` would read no time.
    pub fn revived<T: DueWhileLiving>(
        removed: On<'_, '_, Remove<Self>>,
        parts: Query<'_, '_, (&StableId, &T)>,
        index: Option<ResMut<'_, DueIndex<T>>>,
    ) {
        let entity = removed.entity;
        if let (Ok((&id, part)), Some(mut index)) = (parts.get(entity), index) {
            index.push(part.living_due(), id, entity);
        }
    }
}

impl SimComponent for Dead {
    const NAME: &'static str = "units.dead";
    type Host = UnitEntity;

    // A mark, which holds nothing.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for Dead {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}
