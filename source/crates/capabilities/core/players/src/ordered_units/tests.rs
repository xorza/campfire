use bevy_ecs::system::RunSystemOnce;
use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_sim::IdAllocator;

use super::*;
use crate::command_source::CommandSource;

#[test]
fn an_order_to_a_leader_and_a_spawn_of_its_reaches_each_spawn_once() {
    // A leader of player 0 with two living spawns, and a unit of player 1.
    let mut world = World::new();
    world.init_resource::<EntityIndex>();
    let mut ids = IdAllocator::default();
    let [leader, first, second, other, gone] = [(); 5].map(|()| ids.allocate());
    let own = Owner::new(PlayerSlot::new(0));
    let mut spawns = LivingSpawns::with_capacity(2);
    spawns.push(first);
    spawns.push(second);
    world.spawn((leader, own, Leader, spawns));
    world.spawn((first, own));
    world.spawn((second, own));
    world.spawn((other, Owner::new(PlayerSlot::new(1))));
    let carried = |world: &mut World, slot, named: &'static [StableId]| {
        let ids = move |mut units: OrderedUnits<'_, '_, ()>| {
            let order = TickCommand {
                player_slot: PlayerSlot::new(slot),
                number: 0,
                directive: (),
                source: CommandSource::Player,
                units: named,
            };
            let read: Vec<StableId> = units.controlled(&order).map(|unit| unit.0).collect();
            let mut changed = Vec::new();
            units.for_each_mut(&order, |id, _, ()| changed.push(id));
            assert_eq!(read, changed);
            read
        };
        world.run_system_once(ids).unwrap()
    };
    let named = |ids: &[StableId]| -> &'static [StableId] { ids.to_vec().leak() };
    // The leader alone passes its order to both spawns; named with its first spawn, it
    // passes it to the second alone, and the first carries it once, in the order's order.
    assert_eq!(carried(&mut world, 0, named(&[leader])), [first, second]);
    assert_eq!(
        carried(&mut world, 0, named(&[leader, first])),
        [second, first]
    );
    assert_eq!(
        carried(&mut world, 0, named(&[leader, first, second])),
        [first, second]
    );
    // A unit of another player, and one that is gone, carry out none of a player's order,
    // and another player's order reaches none of the leader's spawns.
    assert_eq!(
        carried(&mut world, 0, named(&[second, other, gone])),
        [second]
    );
    assert_eq!(carried(&mut world, 1, named(&[leader, other])), [other]);
}
