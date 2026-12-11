use bevy::app::{App, Update};
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::resource_exists;
use bevy::math::Vec3;
use bevy::transform::components::Transform;
use campfire_math::Num;
use campfire_sim::{IdAllocator, Position};
use campfire_units::{BodyUnit, Life};
use campfire_values::{Team, UnitType};

use super::*;
use crate::hud::gauge::Layout;
use crate::hud::gauged::{GaugeBars, GaugeParts, GaugeStand, Gauged};
use crate::test_app;
use crate::view::ViewPlugin;
use crate::view::view_systems::ViewSystems;

#[test]
fn a_unit_shows_the_badge_of_its_level_from_2_by_its_stand_and_none_at_level_1() {
    // A unit drawn, its root gauged with a badge on its stand, and two levels' materials, of
    // levels 2 and 3: at level 1 the badge is hidden; at 2 it shows the first, at 3 the second,
    // and at 4, past the last, none; dead, none; back from its death, the first again.
    let mut app = test_app::view();
    app.add_plugins(ViewPlugin);
    app.add_systems(
        Update,
        LevelBadges::show
            .run_if(resource_exists::<LevelBadges>)
            .after(ViewSystems),
    );
    let unit = app
        .world_mut()
        .spawn((
            IdAllocator::default().allocate(),
            BodyUnit,
            Position::from((0, 0, 0)),
            Team::new(0),
            UnitType::new(0),
            Life::full(Num::int(100)),
            Level::new(1).unwrap(),
        ))
        .id();
    app.update();
    let root = app.world().get::<Drawing>(unit).unwrap().root();
    let stand = app
        .world_mut()
        .spawn((GaugeStand, Transform::default(), ChildOf(root)))
        .id();
    let materials = [(); 2].map(|()| {
        app.world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default())
    });
    let badge = app
        .world_mut()
        .spawn((
            LevelBadge,
            MeshMaterial3d(Handle::<StandardMaterial>::default()),
            Layout::badge(),
            Visibility::Hidden,
            ChildOf(stand),
        ))
        .id();
    app.world_mut().insert_resource(LevelBadges(
        materials
            .iter()
            .map(|material| BadgeMaterial {
                image: Handle::default(),
                rect: Rect::new(0.0, 0.0, 16.0, 16.0),
                material: material.clone(),
                fitted: true,
            })
            .collect(),
    ));
    let bars = app.world_mut().spawn((GaugeBars, ChildOf(stand))).id();
    app.world_mut().entity_mut(root).insert(Gauged {
        stand: Some(GaugeParts {
            stand,
            bars,
            badge: Some(badge),
            icon: None,
        }),
        slots: None,
    });
    app.update();
    let shown = |app: &App| {
        let world = app.world();
        let visible = *world.get::<Visibility>(badge).unwrap() == Visibility::Inherited;
        let material = &world
            .get::<MeshMaterial3d<StandardMaterial>>(badge)
            .unwrap()
            .0;
        visible.then(|| materials.iter().position(|held| held == material))
    };
    assert_eq!(shown(&app), None);
    // The badge stands left of the life bar, (64 / 2 + 2 + 12 / 2) = 40 to the left, at its
    // height, 12 square.
    let placed = *app.world().get::<Transform>(badge).unwrap();
    assert_eq!(placed.translation.x, -40.0);
    assert_eq!(placed.scale, Vec3::new(12.0, 1.0, 12.0));
    for (level, expected) in [(2, Some(Some(0))), (3, Some(Some(1))), (4, None)] {
        *app.world_mut().get_mut::<Level>(unit).unwrap() = Level::new(level).unwrap();
        app.update();
        assert_eq!(shown(&app), expected, "level {level}");
    }
    *app.world_mut().get_mut::<Level>(unit).unwrap() = Level::new(2).unwrap();
    app.world_mut().entity_mut(unit).insert(Dead);
    app.update();
    assert_eq!(shown(&app), None);
    app.world_mut().entity_mut(unit).remove::<Dead>();
    app.update();
    assert_eq!(shown(&app), Some(Some(0)));
    // A rectangle of a texture, as its share: (16, 0) to (32, 16) of 64 by 32 scales by a
    // quarter and a half, and moves a quarter across.
    let uv = badge_uv(Rect::new(16.0, 0.0, 32.0, 16.0), Vec2::new(64.0, 32.0));
    assert_eq!(
        uv,
        Affine2::from_scale_angle_translation(Vec2::new(0.25, 0.5), 0.0, Vec2::new(0.25, 0.0))
    );
}
