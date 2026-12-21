use bevy_ecs::component::{Component, ComponentId};
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::EntityIndex;

/// The shuffle a record runs after each tick of its match: each entity of a stable id takes a part
/// of no meaning and gives it back, from the highest id down, so the next tick's queries meet the
/// entities of each archetype in reverse id order, where the replay of the match's log meets them
/// in the order they came, and an order that reaches the state is a tick whose hash the replay
/// does not give again (02-engine-core.md, The archetype shuffle).
#[derive(Debug, Default)]
pub struct ArchetypeShuffle {
    /// Scratch for the entities, by stable id.
    entities: Vec<Entity>,
}

/// The part of no meaning the shuffle moves each entity by, which no system reads.
#[derive(Component, Debug)]
struct Shuffled;

impl ArchetypeShuffle {
    /// The part the shuffle moves each entity by, once a shuffle of `world` registered it; no
    /// entity holds it past a shuffle.
    pub fn part(world: &World) -> Option<ComponentId> {
        world.components().component_id::<Shuffled>()
    }

    /// Moves each entity of `world`'s match into the archetype of its parts and `Shuffled`, then
    /// back, from the highest stable id down each time: a move out of a table swaps the table's
    /// last entity into the place it left, so it is the second walk, of entities that all left
    /// their tables, that lays each table out in reverse id order.
    pub(crate) fn shuffle(&mut self, world: &mut World) {
        self.entities.clear();
        let index = world.resource::<EntityIndex>().iter();
        self.entities.extend(index.map(|(_, entity)| entity));
        for &entity in self.entities.iter().rev() {
            world.entity_mut(entity).insert(Shuffled);
        }
        for &entity in self.entities.iter().rev() {
            world.entity_mut(entity).remove::<Shuffled>();
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_sim::{IdAllocator, StableId};

    use super::*;

    #[test]
    fn a_shuffle_lays_each_table_out_in_reverse_id_order_and_leaves_no_part() {
        let mut world = World::new();
        world.init_resource::<EntityIndex>();
        let mut ids = IdAllocator::default();
        let units: [StableId; 3] = [(); 3].map(|()| ids.allocate());
        for id in units {
            world.spawn(id);
        }
        let mut query = world.query::<&StableId>();
        ArchetypeShuffle::default().shuffle(&mut world);
        let order: Vec<_> = query.iter(&world).copied().collect();
        assert_eq!(order, [units[2], units[1], units[0]]);
        let part = ArchetypeShuffle::part(&world).unwrap();
        let mut held = world
            .archetypes()
            .iter()
            .filter(|archetype| !archetype.is_empty());
        assert!(held.all(|archetype| !archetype.contains(part)));
    }
}
