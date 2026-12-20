use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::system::RunSystemOnce;
use bevy_ecs::world::World;
use campfire_geometry::Polygon;
use campfire_math::Num;
use campfire_sim::{EntityIndex, IdAllocator, Position, SimResource, StableId};
use campfire_units::{BodyUnit, Dead, MapRegion, RegionBook};
use campfire_values::RegionId;

use crate::region_visits::{RegionVisits, Visit};

#[test]
fn a_watched_region_knows_who_came_and_who_left_since_the_tick_before() {
    // Two watched squares of 10 m, from 0 and from 5, and one unwatched between them by its id:
    // a unit at 2 stands in the first alone, one at 7 in both, one at 30 in none.
    let square = |from: i64, watched| {
        let to = from + 10;
        let corners = [[from, 0], [to, 0], [to, 10], [from, 10]];
        let area = Polygon::new(corners.map(|corner| corner.map(Num::int))).unwrap();
        MapRegion::new(area, watched)
    };
    let [first, unwatched, second] = [0, 1, 2].map(RegionId::new);
    let mut world = World::new();
    world.init_resource::<EntityIndex>();
    world.init_resource::<RegionVisits>();
    world.insert_resource(RegionBook::new(vec![
        square(0, true),
        square(0, false),
        square(5, true),
    ]));
    let mut ids = IdAllocator::default();
    let [near, both, out] = [2, 7, 30].map(|x| {
        let id = ids.allocate();
        world.spawn((id, BodyUnit, Position::from((x, 0, 1))));
        id
    });
    let visit = |region, unit| Visit { region, unit };
    let step = |world: &mut World| {
        world.run_system_once(RegionVisits::follow).unwrap();
        assert!(world.resource::<RegionVisits>().check(world));
        world.resource::<RegionVisits>().clone()
    };
    // Each unit that stands in one as the first tick finds it came into it.
    let visits = step(&mut world);
    let here = vec![visit(first, near), visit(first, both), visit(second, both)];
    assert_eq!(visits.inside, here);
    assert_eq!(visits.entered, here);
    assert_eq!(visits.left, []);
    assert!(visits.has_entered(visit(second, both)));
    assert!(!visits.has_entered(visit(second, near)));
    assert!(!visits.has_entered(visit(unwatched, near)));
    let holds = |visits: &RegionVisits, region, units: [StableId; 3]| {
        units.map(|unit| visits.holds(visit(region, unit)))
    };
    assert_eq!(
        holds(&visits, first, [near, both, out]),
        [true, true, false]
    );
    assert_eq!(holds(&visits, unwatched, [near, both, out]), [false; 3]);
    assert_eq!(
        holds(&visits, second, [near, both, out]),
        [false, true, false]
    );
    // A tick of no move came to nothing, and writes no more after it.
    let visits = step(&mut world);
    assert_eq!((visits.inside, visits.entered), (here, vec![]));
    // One steps from both to the second alone, at its edge; one comes in, riding; one dies in
    // it, which is no leaving.
    let at = |world: &World, id| world.resource::<EntityIndex>().get(id).unwrap();
    let entity = at(&world, both);
    world.entity_mut(entity).insert(Position::from((15, 0, 1)));
    let entity = at(&world, out);
    world
        .entity_mut(entity)
        .insert((Position::from((3, 0, 1)), Disabled));
    let entity = at(&world, near);
    world.entity_mut(entity).insert(Dead);
    let visits = step(&mut world);
    assert_eq!(visits.inside, [visit(first, out), visit(second, both)]);
    assert_eq!(visits.entered, [visit(first, out)]);
    assert_eq!(visits.left, [visit(first, both)]);
    assert!(visits.has_left(visit(first, both)));
    assert!(!visits.has_left(visit(first, near)));
    // The dead one stands in none, the rider where it rides.
    assert_eq!(
        holds(&visits, first, [near, both, out]),
        [false, false, true]
    );
    assert_eq!(
        holds(&visits, second, [near, both, out]),
        [false, true, false]
    );
    // A restore refuses a visit of a region no one watches, one twice, and one that came and is
    // not in.
    let one = |region| RegionVisits {
        inside: vec![visit(region, out)],
        ..RegionVisits::default()
    };
    assert!(one(first).check(&world));
    assert!(!one(unwatched).check(&world));
    assert!(!one(RegionId::new(3)).check(&world));
    let twice = RegionVisits {
        inside: vec![visit(first, out); 2],
        ..RegionVisits::default()
    };
    assert!(!twice.check(&world));
    let outside = RegionVisits {
        entered: vec![visit(first, out)],
        ..RegionVisits::default()
    };
    assert!(!outside.check(&world));
}
