use std::mem;

use bevy_ecs::entity::Entity;
use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_declarations::{Role, Scratch};
use campfire_math::{Num, Vec3};
use campfire_sim::{EntityIndex, IdAllocator, StableId};
use campfire_units::{GroundPoint, MapBook, SpawnAt, Spawner, StatusTags, UnitsWorld};
use campfire_values::{Allegiance, EngineTag, TagProperties, Team};

use crate::beacon_book::BeaconBook;

/// The players' beacons (04-capabilities/control.md, Beacons): units of the mode's beacon type that
/// their players place and remove by their orders, each holding the engine tag `beacon`, whose
/// property keeps it secret to its team and the teams friendly to it.
#[derive(Debug)]
pub struct Beacons;

/// The tick's beacons to place and to remove, in input order, as the orders' check takes them,
/// for `Beacons::apply`. Not state: it empties within the tick. A match that computes no state
/// holds none, as its client places nothing.
#[derive(Resource, Debug, Default)]
pub(crate) struct BeaconQueue {
    placed: Vec<BeaconPlace>,
    removed: Vec<Entity>,
}

/// A beacon to place: its player, and its point on the ground plane, within the map's bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BeaconPlace {
    player_slot: PlayerSlot,
    at: GroundPoint,
}

impl Beacons {
    pub const TAG: EngineTag = EngineTag::new(20, "beacon", TagProperties::NONE.with_secret());

    /// Removes the tick's removed beacons, then places each placed one, in input order: a unit of
    /// the beacon type at its point, its player's, of its player's team, facing 0 degrees.
    pub(super) fn apply(world: &mut World) {
        let mut queue = mem::take(&mut *world.resource_mut::<BeaconQueue>());
        if !queue.removed.is_empty() {
            world.remove_units(&queue.removed);
        }
        if let Some(rule) = world.resource::<BeaconBook>().0 {
            for BeaconPlace { player_slot, at } in queue.placed.drain(..) {
                let player = world
                    .resource::<EntityIndex>()
                    .get(StableId::of_player(player_slot))
                    .expect("a player that orders stands in the match");
                let team = *world
                    .get::<Team>(player)
                    .expect("a player stands on its team");
                let id = world.resource_mut::<IdAllocator>().allocate();
                let spawn = SpawnAt {
                    id,
                    unit_type: rule.unit,
                    side: Allegiance {
                        team,
                        owner: Some(player_slot),
                    },
                    position: Vec3::new(at.x, Num::ZERO, at.z),
                    angle: Num::ZERO,
                    variation: None,
                };
                Spawner::spawn(world, spawn, StatusTags::from([Self::TAG]));
            }
        }
        debug_assert!(queue.placed.is_empty(), "a mode of no beacons places none");
        queue.removed.clear();
        *world.resource_mut::<BeaconQueue>() = queue;
    }
}

impl BeaconQueue {
    /// Places a beacon of `player_slot`'s at `at`, moved within `map`'s bounds, as Zero Hour moves
    /// one past the map to its nearest edge.
    pub(crate) fn place(&mut self, player_slot: PlayerSlot, at: GroundPoint, map: &MapBook) {
        let [x, z] = map.bounds.clamp_ground([at.x, at.z]);
        self.placed.push(BeaconPlace {
            player_slot,
            at: GroundPoint::new(x, z),
        });
    }

    /// How many beacons `player_slot` places this tick so far.
    pub(crate) fn placed_by(&self, player_slot: PlayerSlot) -> usize {
        self.placed
            .iter()
            .filter(|place| place.player_slot == player_slot)
            .count()
    }

    /// Removes the beacon `entity`, once however many orders of the tick remove it, as its leave
    /// callbacks run once.
    pub(crate) fn remove(&mut self, entity: Entity) {
        if !self.removed.contains(&entity) {
            self.removed.push(entity);
        }
    }
}

impl Scratch for BeaconQueue {
    fn installed(role: &Role) -> Option<Self> {
        role.computes_state().then(Self::default)
    }

    fn is_clear(&self) -> bool {
        self.placed.is_empty() && self.removed.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_beacon_removed_twice_in_a_tick_is_removed_once() {
        let [first, second] =
            [Entity::from_raw_u32(1), Entity::from_raw_u32(2)].map(Option::unwrap);
        let mut queue = BeaconQueue::default();
        for entity in [first, second, first] {
            queue.remove(entity);
        }
        assert_eq!(queue.removed, [first, second]);
    }
}
