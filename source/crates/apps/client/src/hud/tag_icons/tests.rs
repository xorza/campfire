use bevy::app::{App, Update};
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::resource_exists;
use bevy::math::Vec3;
use campfire_math::Num;
use campfire_sim::{IdAllocator, Position};
use campfire_units::{BodyUnit, Life};
use campfire_values::{Team, UnitType};

use super::*;
use crate::hud::gauged::{GaugeBars, GaugeParts, GaugeStand, Gauged};
use crate::test_app;
use crate::view::ViewPlugin;
use crate::view::view_systems::ViewSystems;

/// A frame of 16 by `height` pixels, of `material`.
fn frame(material: Handle<StandardMaterial>, height: f32) -> IconFrame {
    IconFrame {
        image: Handle::default(),
        rect: Rect::new(0.0, 0.0, 16.0, height),
        material,
        fitted: true,
    }
}

#[test]
fn a_mark_steps_its_frames_each_frame_ticks_in_a_loop() {
    // Three frames of 2 ticks each: ticks 0 and 1 show the first, 2 and 3 the second, 4 and 5
    // the third, and tick 6 the first again.
    let mark = IconMark {
        tag: Tag::new(0),
        frame_ticks: 2,
        frames: (0..3).map(|_| frame(Handle::default(), 16.0)).collect(),
        at: 0,
    };
    let frames: Vec<usize> = (0..8).map(|tick| mark.frame_at(Tick::new(tick))).collect();
    assert_eq!(frames, [0, 0, 1, 1, 2, 2, 0, 0]);
}

#[test]
fn a_unit_shows_the_icon_of_its_marked_tag_over_its_bars_stepping_with_the_ticks() {
    // A unit drawn, its root gauged with an icon on its stand, and a mark of tag 2 of two frames
    // of 3 ticks each, 16 by 12 and 16 by 20 pixels: with no tag, the icon is hidden; given tag
    // 2 in tick 0, it shows the first frame, and in tick 3 the second; tag 2 taken away hides
    // it, given back while dead does not show it, and the unit back from its death shows it at
    // the frame of its tick.
    let mut app = test_app::view();
    app.add_plugins(ViewPlugin);
    app.add_systems(
        Update,
        TagIcons::show
            .run_if(resource_exists::<TagIcons>)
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
        ))
        .id();
    app.update();
    let root = app.world().get::<Drawing>(unit).unwrap().root();
    let world = app.world_mut();
    let stand = world
        .spawn((GaugeStand, Transform::default(), ChildOf(root)))
        .id();
    let bars = world.spawn((GaugeBars, ChildOf(stand))).id();
    let quad = (
        TagIconQuad,
        MeshMaterial3d(Handle::<StandardMaterial>::default()),
        Transform::default(),
        Visibility::Hidden,
        ChildOf(stand),
    );
    let quad = world.spawn(quad).id();
    let materials = [(); 2].map(|()| {
        world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default())
    });
    let tag = Tag::new(2);
    world.insert_resource(TagIcons {
        marks: vec![IconMark {
            tag,
            frame_ticks: 3,
            frames: vec![
                frame(materials[0].clone(), 12.0),
                frame(materials[1].clone(), 20.0),
            ],
            at: 0,
        }],
        shown: Vec::new(),
    });
    world.entity_mut(root).insert(Gauged {
        stand: Some(GaugeParts {
            stand,
            bars,
            badge: None,
            icon: Some(quad),
        }),
        slots: None,
    });
    let at = |app: &mut App, tick: u64| {
        app.insert_resource(SimTick::new(Tick::new(tick)));
        app.update();
        let world = app.world();
        let visible = *world.get::<Visibility>(quad).unwrap() == Visibility::Inherited;
        let material = &world
            .get::<MeshMaterial3d<StandardMaterial>>(quad)
            .unwrap()
            .0;
        let placed = world.get::<Transform>(quad).unwrap();
        visible.then(|| {
            let frame = materials.iter().position(|held| held == material);
            (frame, placed.translation, placed.scale)
        })
    };
    let tags = |app: &mut App, tags: TagSet| {
        app.world_mut().entity_mut(unit).insert(UnitTags {
            tags,
            ..UnitTags::default()
        });
    };
    assert_eq!(at(&mut app, 0), None);
    // Its left edge at the life bar's left end, 32 left of the stand's middle, and its bottom on
    // the bar's top, 16 + 6 / 2 = 19 up: a frame of 16 by 12 stands at x −32 + 8 = −24, at z
    // −(19 + 6) = −25.
    tags(&mut app, TagSet::NONE.with(tag));
    let first = Some((
        Some(0),
        Vec3::new(-24.0, 0.5, -25.0),
        Vec3::new(16.0, 1.0, 12.0),
    ));
    assert_eq!(at(&mut app, 0), first);
    assert_eq!(at(&mut app, 2), first);
    // Tick 3: the second frame, 20 high, at z −(19 + 10) = −29.
    let second = Some((
        Some(1),
        Vec3::new(-24.0, 0.5, -29.0),
        Vec3::new(16.0, 1.0, 20.0),
    ));
    assert_eq!(at(&mut app, 3), second);
    tags(&mut app, TagSet::NONE);
    assert_eq!(at(&mut app, 4), None);
    app.world_mut().entity_mut(unit).insert(Dead);
    tags(&mut app, TagSet::NONE.with(tag));
    assert_eq!(at(&mut app, 6), None);
    assert_eq!(app.world().resource::<TagIcons>().shown, []);
    app.world_mut().entity_mut(unit).remove::<Dead>();
    let back = Some((
        Some(0),
        Vec3::new(-24.0, 0.5, -25.0),
        Vec3::new(16.0, 1.0, 12.0),
    ));
    assert_eq!(at(&mut app, 7), back);
}
