use bevy::ecs::query::With;
use bevy::ecs::system::RunSystemOnce;
use bevy::ecs::world::World;
use campfire_declarations::ByIdBuilder;
use campfire_math::Num;
use campfire_orders::{GuardBook, GuardTargets, Orders};
use campfire_sim::{IdAllocator, MatchRate};
use campfire_values::{ActionId, UnitType};
use campfire_vision::Watch;

use crate::command_panel::aimed_command::{AimedCommand, PointCommand};
use crate::command_panel::radius_cursor::RadiusCursor;
use crate::selection::Selection;
use crate::test_app;
use crate::view::ground_decals::{GroundDecals, ShownDecal};

#[test]
fn an_aimed_cast_or_guard_shows_its_decal_in_place_of_the_aim_before() {
    // The bomb's look gives a cursor of 170 m, the scan's none: the bomb's shows, once
    // however often it is aimed, and a scan's or an attack move's none.
    let (bomb, scan) = (ActionId::new(1), ActionId::new(2));
    let mut app = test_app::view();
    app.insert_resource(GroundDecals::of_cursors([(bomb, 170.0)]));
    let world = app.world_mut();
    let mut ids = IdAllocator::default();
    let unit = ids.allocate();
    let cast = |action| {
        AimedCommand::Point(PointCommand::Cast {
            unit,
            slot: 0,
            action,
        })
    };
    let shown = |world: &mut World, aim| {
        world.insert_resource(aim);
        world.run_system_once(RadiusCursor::show).unwrap();
        let mut shown = world.query_filtered::<&ShownDecal, With<RadiusCursor>>();
        let radii = shown.iter(world).map(|shown| shown.sized.radius);
        radii.collect::<Vec<_>>()
    };
    assert_eq!(shown(world, cast(bomb)), [170.0]);
    assert_eq!(shown(world, cast(bomb)), [170.0]);
    assert_eq!(shown(world, cast(scan)), [0.0; 0]);
    let attack_move = AimedCommand::Point(PointCommand::AttackMove);
    assert_eq!(shown(world, attack_move), [0.0; 0]);
    // A guard's decal is the mode's inner ratio of 1.5 of the watch of the selection's first
    // unit, of a type that watches to 100 m: 150 m; of no selection, of a type of no watch, or of
    // a mode of no guard, none.
    let guard = AimedCommand::Point(PointCommand::Guard(GuardTargets::All));
    world.insert_resource(MatchRate::new(30.try_into().unwrap()));
    world.insert_resource(GuardBook::default());
    Orders::load_guard(world, [Num::int(3) / 2, Num::int(2)], [1000; 3]);
    let mut watches = ByIdBuilder::default();
    watches.set(UnitType::new(0), Watch::new(Num::int(100)).unwrap());
    world.insert_resource(watches.build());
    let [seer, blind] = [UnitType::new(0), UnitType::new(1)];
    let [first, second] = [ids.allocate(), ids.allocate()];
    world.spawn((first, seer));
    world.spawn((second, blind));
    assert_eq!(shown(world, guard), [0.0; 0]);
    world
        .resource_mut::<Selection>()
        .pick(&[first, second], |_| None);
    assert_eq!(shown(world, guard), [150.0]);
    world.resource_mut::<Selection>().pick(&[second], |_| None);
    assert_eq!(shown(world, guard), [0.0; 0]);
    world.resource_mut::<Selection>().pick(&[first], |_| None);
    world.insert_resource(GuardBook::default());
    assert_eq!(shown(world, guard), [0.0; 0]);
}
