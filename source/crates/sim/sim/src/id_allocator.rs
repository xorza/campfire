use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_common::Tick;
use serde::{Deserialize, Serialize};

use crate::sim_state::SimResource;
use crate::stable_id::StableId;

/// Hands out stable ids in order. An id is never reused, so a despawned entity's id keeps its
/// meaning; the next id is state, since two worlds that differ in it diverge at the next spawn.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdAllocator {
    next: u64,
}

impl IdAllocator {
    /// Whether `id` was handed out, so the allocator will never hand it out again.
    pub(crate) const fn is_issued(&self, id: StableId) -> bool {
        id.get() < self.next
    }

    pub const fn allocate(&mut self) -> StableId {
        let id = StableId::new(self.next);
        debug_assert!(id.is_allocated(), "the allocator hands out no named id");
        self.next = self.next.checked_add(1).expect("stable ids exhausted");
        id
    }

    /// The first of `count` ids handed out in a row, each never again, as `count` allocations
    /// give them; the next one, unspent, for none.
    pub fn allocate_run(&mut self, count: u64) -> StableId {
        let first = StableId::new(self.next);
        self.next = self.next.checked_add(count).expect("stable ids exhausted");
        debug_assert!(
            self.next <= StableId::MATCH.get(),
            "the allocator hands out no named id"
        );
        first
    }
}

impl SimResource for IdAllocator {
    const NAME: &'static str = "sim.id_allocator";

    // The restore checks it against the ids in use.
    fn check(&self, _: &World) -> bool {
        self.next <= Tick::LIMIT.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restored_allocator_is_at_most_the_limit_and_allocates_from_it() {
        let world = World::new();
        let mut last = IdAllocator {
            next: Tick::LIMIT.get(),
        };
        assert!(last.check(&world));
        assert_eq!(last.allocate(), StableId::new(Tick::LIMIT.get()));
        assert!(!last.check(&world));
    }

    #[test]
    fn a_run_hands_out_its_ids_as_as_many_allocations_would() {
        // From 5, a run of 3 gives 5, 6 and 7, and the next allocation 8; a run of none gives
        // the next id, 8, and spends none.
        let mut ids = IdAllocator { next: 5 };
        assert_eq!(ids.allocate_run(3), StableId::new(5));
        assert_eq!(ids.allocate_run(0), StableId::new(8));
        assert_eq!(ids.allocate(), StableId::new(8));
    }
}
