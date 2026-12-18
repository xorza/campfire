use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::name::Name;
use bevy::ecs::system::{In, RunSystemOnce};
use bevy::ecs::world::World;

use super::*;

/// Shows the flash of a shot of `nodes`, for 100 ms from now.
fn shot_shows(
    In(nodes): In<Vec<Entity>>,
    (mut flashes, time): (ResMut<'_, MuzzleFlashes>, Res<'_, Time<ViewClock>>),
    mut visibilities: Query<'_, '_, &mut Visibility>,
) {
    let until = time.elapsed() + Duration::from_millis(100);
    flashes.show(&nodes, until, &mut visibilities);
}

#[test]
fn a_shot_shows_its_flash_for_its_time_and_a_later_shot_from_then() {
    // A drawing of two models, each of a hidden flash, which a barrel's flash names both of, and
    // a hull it names none of.
    let mut world = World::new();
    world.init_resource::<Time<ViewClock>>();
    world.init_resource::<MuzzleFlashes>();
    let root = world.spawn(Name::new("root")).id();
    let flash = |world: &mut World, parent| {
        let flash = (Name::new("tank.flash"), Visibility::Hidden, ChildOf(parent));
        world.spawn(flash).id()
    };
    let [one, two] = [(); 2].map(|()| world.spawn(ChildOf(root)).id());
    let flashes = [flash(&mut world, one), flash(&mut world, two)];
    let hull = (Name::new("tank.hull"), Visibility::Hidden, ChildOf(one));
    let hull = world.spawn(hull).id();
    let show = |world: &mut World| {
        world
            .run_system_once_with(shot_shows, flashes.to_vec())
            .unwrap();
    };
    let at = |world: &mut World, ms| {
        let mut time = world.resource_mut::<Time<ViewClock>>();
        let past = Duration::from_millis(ms) - time.elapsed();
        time.advance_by(past);
        world.run_system_once(MuzzleFlashes::hide_ended).unwrap();
        let seen = |node| world.get::<Visibility>(node).copied();
        [seen(flashes[0]), seen(flashes[1]), seen(hull)]
    };
    let (on, off) = (Some(Visibility::Inherited), Some(Visibility::Hidden));
    // A shot at 0 ms shows both flashes, and the hull stays hidden; they hide at 100 ms.
    show(&mut world);
    assert_eq!(at(&mut world, 99), [on, on, off]);
    assert_eq!(at(&mut world, 100), [off, off, off]);
    // A shot at 100 ms, and one at 150 ms, which shows them from then, until 250 ms.
    show(&mut world);
    assert_eq!(at(&mut world, 150), [on, on, off]);
    show(&mut world);
    assert_eq!(at(&mut world, 249), [on, on, off]);
    // The second model goes; at 250 ms the first's flash hides, and none is left.
    world.despawn(two);
    assert_eq!(at(&mut world, 250), [off, None, off]);
    assert_eq!(world.resource::<MuzzleFlashes>().shown, []);
}
