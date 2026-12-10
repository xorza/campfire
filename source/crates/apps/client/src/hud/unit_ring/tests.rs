use bevy::ecs::hierarchy::Children;
use bevy::ecs::world::World;
use campfire_sim::{IdAllocator, Position};
use campfire_units::{Avatar, BodyUnit, Leader, LivingSpawns};
use campfire_values::{Team, UnitType};

use super::*;
use crate::hud::HudPlugin;
use crate::selection::Selection;
use crate::test_app;
use crate::view::ViewPlugin;

#[test]
fn a_selected_unit_is_ringed_at_its_reach_once_drawn_until_it_leaves_the_selection() {
    let mut app = test_app::view();
    app.add_plugins((ViewPlugin, HudPlugin));
    app.update();
    let mut ids = IdAllocator::default();
    let team = Team::new(0);
    let [tower_id, hero_id] = [ids.allocate(), ids.allocate()];
    let tower = app
        .world_mut()
        .spawn((
            tower_id,
            BodyUnit,
            Position::from((0, 0, 0)),
            team,
            UnitType::new(0),
        ))
        .id();
    // The rings under `unit`'s drawing: the scale of each.
    let rings = |world: &World, unit: Entity| -> Vec<Vec3> {
        let ring = &world.resource::<HudPalette>().unit_ring;
        let root = world.get::<Drawing>(unit).unwrap().root();
        world
            .get::<Children>(root)
            .unwrap()
            .iter()
            .copied()
            .filter(|&child| {
                world
                    .get::<Mesh3d>(child)
                    .is_some_and(|mesh| mesh.0 == *ring)
            })
            .map(|child| {
                let transform = world.get::<Transform>(child).unwrap();
                assert_eq!(transform.translation, Vec3::Y * SELECTED_LIFT);
                transform.scale
            })
            .collect()
    };
    // The tower and the hero, not held yet, selected: the tower, of no owner and no walk, is a
    // structure of reach 0.9 m, ringed as it is drawn.
    app.world_mut()
        .resource_mut::<Selection>()
        .pick(&[tower_id, hero_id], |_| None);
    app.update();
    assert_eq!(rings(app.world(), tower), [Vec3::splat(0.9)]);
    // The hero arrives, a player's avatar, of reach 0.5 m: ringed as it is drawn, with no
    // change of the selection.
    let hero = app
        .world_mut()
        .spawn((
            hero_id,
            BodyUnit,
            Position::from((4, 0, 0)),
            team,
            UnitType::new(0),
            Avatar,
        ))
        .id();
    app.update();
    assert_eq!(rings(app.world(), hero), [Vec3::splat(0.5)]);
    assert_eq!(rings(app.world(), tower).len(), 1);
    // The hero alone selected: the tower's ring goes, the hero keeps its one.
    app.world_mut()
        .resource_mut::<Selection>()
        .pick(&[hero_id], |_| None);
    app.update();
    assert_eq!(rings(app.world(), tower), []);
    assert_eq!(rings(app.world(), hero), [Vec3::splat(0.5)]);

    // A leader of two living spawns selected: each spawn is ringed, at the tower's reach as each
    // is a structure as it stands, and the leader not (02-engine-core.md, A member picks as its
    // leader).
    let [leader_id, first_id, second_id] = [ids.allocate(), ids.allocate(), ids.allocate()];
    let mut living = LivingSpawns::with_capacity(2);
    living.push(first_id);
    living.push(second_id);
    let unit = |id, x: i32| {
        (
            id,
            BodyUnit,
            Position::from((x, 0, 8)),
            team,
            UnitType::new(0),
        )
    };
    let leader = app
        .world_mut()
        .spawn((unit(leader_id, 0), Leader, living))
        .id();
    let [first, second] =
        [(first_id, -2), (second_id, 2)].map(|(id, x)| app.world_mut().spawn(unit(id, x)).id());
    app.world_mut()
        .resource_mut::<Selection>()
        .pick(&[leader_id], |_| None);
    app.update();
    assert_eq!(rings(app.world(), first), [Vec3::splat(0.9)]);
    assert_eq!(rings(app.world(), second), [Vec3::splat(0.9)]);
    assert_eq!(rings(app.world(), leader), []);
    assert_eq!(rings(app.world(), hero), []);
    // The leader and its first spawn both selected: the spawn is ringed once.
    app.world_mut()
        .resource_mut::<Selection>()
        .pick(&[leader_id, first_id], |_| None);
    app.update();
    assert_eq!(rings(app.world(), first), [Vec3::splat(0.9)]);
}
