use bevy_ecs::component::Component;
use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::world::DeferredWorld;
use campfire_common::{PlayerSlot, StableNumber};
use serde::{Deserialize, Serialize};

use crate::stable_id::entity_index::EntityIndex;
use crate::stable_id::state_changes::StateChanges;

pub(crate) mod entity_index;
pub(crate) mod state_changes;

/// An entity's identity in the sim, the protocol and replays. Unlike Bevy's `Entity`, it is
/// allocated in order and never reused, or, for an entity a match holds once, named: the match's
/// own and each player's take fixed ids past every id the allocator hands out, so their spawn
/// moves no unit's id, nor a draw or a think keyed by it. It is immutable, so it changes only by
/// an insert, which the hooks keep `EntityIndex` in step with.
#[derive(
    Component, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[component(immutable, on_insert = index_on_insert, on_discard = unindex_on_discard)]
#[serde(transparent)]
pub struct StableId(u64);

/// Its number, by which a geometry index orders it.
impl From<StableId> for u64 {
    fn from(id: StableId) -> Self {
        id.0
    }
}

/// Its number, as a plain value holds it.
impl From<StableId> for StableNumber {
    fn from(id: StableId) -> Self {
        Self::new(id.0)
    }
}

/// The id a plain value holds by its number.
impl From<StableNumber> for StableId {
    fn from(number: StableNumber) -> Self {
        Self(number.get())
    }
}

impl StableId {
    /// The first named id, past `Tick::LIMIT`, which bounds the allocator: the match's entity's.
    pub const MATCH: Self = Self(1 << 63);

    /// The id a script holds as `id`; `None` for a negative one, of no unit.
    pub fn from_int(id: i64) -> Option<Self> {
        u64::try_from(id).ok().map(Self)
    }

    pub(crate) const fn new(value: u64) -> Self {
        Self(value)
    }

    /// The named id of player `player_slot`'s entity, after the match's.
    pub const fn of_player(player_slot: PlayerSlot) -> Self {
        Self(Self::MATCH.0 + 1 + player_slot.get() as u64)
    }

    /// Whether the allocator handed the id out, so it is not named.
    pub const fn is_allocated(self) -> bool {
        self.0 < Self::MATCH.0
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

fn index_on_insert(mut world: DeferredWorld<'_>, context: HookContext) {
    let id = *world
        .get::<StableId>(context.entity)
        .expect("on_insert runs on an entity with a StableId");
    let previous = world
        .resource_mut::<EntityIndex>()
        .insert(id, context.entity);
    assert!(previous.is_none(), "{id:?} is already in use");
    if let Some(mut changes) = world.get_resource_mut::<StateChanges>() {
        changes.gain(id);
    }
}

fn unindex_on_discard(mut world: DeferredWorld<'_>, context: HookContext) {
    let id = *world
        .get::<StableId>(context.entity)
        .expect("on_discard runs on an entity with a StableId");
    world.resource_mut::<EntityIndex>().remove(id);
    if let Some(mut changes) = world.get_resource_mut::<StateChanges>() {
        changes.lose(id);
    }
}

#[cfg(test)]
mod tests;
