use bevy::app::App;
use bevy::asset::AssetApp;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::world::World;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::time::{TimeUpdateStrategy, Virtual};

use super::*;
use crate::hud::HudPlugin;
use crate::test_app;

/// A look of two frames of 30 ms of `image`, 16 by 8 pixels side by side, shown 4 s and fading
/// over its last 1, rising 15 a second, each pixel 1.3 of the screen's.
fn look(image: &Handle<Image>) -> MarkLook {
    let frame = |left| MarkFrame {
        image: image.clone(),
        rect: Rect::new(left, 0.0, left + 16.0, 8.0),
    };
    MarkLook {
        frames: vec![frame(0.0), frame(16.0)],
        frame_ms: 30,
        show: Duration::from_secs(4),
        fade: Duration::from_secs(1),
        rise: 15.0,
        scale: 1.3,
    }
}

#[test]
fn a_mark_loops_its_frames_rises_and_fades_over_its_shows_end() {
    let look = look(&Handle::default());
    let at = |ms| look.pose(Duration::from_millis(ms));
    // At its start, its first frame, whole, at its unit's place; at 30 ms its second; at 60 its
    // first again, 15 × 0.06 = 0.9 up.
    assert_eq!(
        at(0),
        MarkPose {
            frame: 0,
            alpha: 1.0,
            lift: 0.0
        }
    );
    assert_eq!([at(29).frame, at(30).frame, at(60).frame], [0, 1, 0]);
    assert_eq!(at(60).lift, 0.9);
    // Whole up to its last second, then fading: 3 s in, whole; 3.5 s in, half; 3.75 s, a
    // quarter; at its end, none, 15 × 4 = 60 up.
    assert_eq!(
        [at(3000).alpha, at(3500).alpha, at(3750).alpha],
        [1.0, 0.5, 0.25]
    );
    assert_eq!([at(4000).alpha, at(4000).lift], [0.0, 60.0]);
}

#[test]
fn a_rise_shows_a_mark_over_its_unit_that_rises_fades_and_goes_and_past_the_most_the_oldest_goes() {
    let mut app = test_app::view();
    app.init_asset::<Image>();
    app.add_message::<LevelRise>();
    app.world_mut()
        .run_system_cached(HudPlugin::set_palette)
        .unwrap();
    // A texture of 32 by 8 pixels, the two frames side by side.
    let texture = Image::new_fill(
        Extent3d {
            width: 32,
            height: 8,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[255; 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    let image = app.world_mut().resource_mut::<Assets<Image>>().add(texture);
    app.world_mut().insert_resource(PromotionMarks {
        look: look(&image),
        shown: Vec::new(),
    });
    // Steps longer than the virtual clock's quarter of a second.
    let mut clock = app.world_mut().resource_mut::<Time<Virtual>>();
    clock.set_max_delta(Duration::from_secs(4));
    let step = |app: &mut App, ms| {
        let step = Duration::from_millis(ms);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(step));
        app.update();
        app.world_mut()
            .run_system_cached(PromotionMarks::show)
            .unwrap();
    };
    // The one mark's root's place, its quad's scale, its material's alpha and its texture's
    // offset across.
    let mark = |world: &World| {
        let marks = world.resource::<PromotionMarks>();
        let [shown] = marks.shown.as_slice() else {
            panic!("one mark shows");
        };
        let place = world.get::<Transform>(shown.root).unwrap().translation;
        let scale = world.get::<Transform>(shown.quad).unwrap().scale;
        let materials = world.resource::<Assets<StandardMaterial>>();
        let material = materials.get(&shown.material).unwrap();
        let across = material.uv_transform.translation.x;
        (place, scale, material.base_color.alpha(), across)
    };
    let unit = Entity::PLACEHOLDER;
    let at = Vec3::new(3.0, 1.0, 4.0);
    app.world_mut().write_message(LevelRise { unit, at });
    step(&mut app, 0);
    // At its frame, at its unit's place, of no size yet and clear; from the next, at its start, its
    // first frame, half the texture's width, 16 × 1.3 by 8 × 1.3, whole, on a stand under its
    // root.
    assert_eq!(mark(app.world()), (at, Vec3::ZERO, 0.0, 0.0));
    step(&mut app, 0);
    let size = Vec3::new(16.0 * 1.3, 1.0, 8.0 * 1.3);
    assert_eq!(mark(app.world()), (at, size, 1.0, 0.0));
    let root = app.world().resource::<PromotionMarks>().shown[0].root;
    let stand = app.world().get::<Children>(root).unwrap()[0];
    assert!(app.world().get::<GaugeStand>(stand).is_some());
    // 30 ms in, its second frame, half across, 15 × 0.03 = 0.45 up.
    step(&mut app, 30);
    assert_eq!(mark(app.world()), (at + Vec3::Y * 0.45, size, 1.0, 0.5));
    // 3.5 s in, at its first frame again, 3500 / 30 = 116 frames, an even count, half faded.
    step(&mut app, 3470);
    assert_eq!(mark(app.world()), (at + Vec3::Y * 52.5, size, 0.5, 0.0));
    // At 4 s, gone, its root with it.
    step(&mut app, 500);
    assert!(app.world().resource::<PromotionMarks>().shown.is_empty());
    assert!(app.world().get_entity(root).is_err());
    // Past the most, the oldest goes: 65 rises keep 64, from the second on.
    for index in 0..=PromotionMarks::MOST_SHOWN {
        let at = Vec3::X * f32::from(u8::try_from(index).unwrap());
        app.world_mut().write_message(LevelRise { unit, at });
    }
    step(&mut app, 0);
    let marks = &app.world().resource::<PromotionMarks>().shown;
    let first = marks.iter().map(|mark| mark.at.x).next();
    assert_eq!(
        (marks.len(), first),
        (PromotionMarks::MOST_SHOWN, Some(1.0))
    );
}
