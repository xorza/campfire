use bevy::camera::{ComputedCameraValues, RenderTargetInfo};
use bevy::ecs::system::In;
use bevy::ecs::world::World;
use bevy::math::Mat4;
use bevy::window::WindowResolution;
use campfire_console::ShotAsk;
use campfire_sim::IdAllocator;

use super::*;
use crate::view::drawing::DrawingOf;

/// A world the view's console answers in: a window of 1600 × 1200 pixels at a scale of 2, so
/// 800 × 600 points, and a camera at the origin that looks down −z and shows a point `[x, y]`
/// at the window's point `[400 + x, 300 − y]`, from its place to 1000 m ahead.
fn console_world() -> World {
    let mut world = World::new();
    world.init_resource::<EntityIndex>();
    world.init_resource::<ReceivedTick>();
    world.init_resource::<Time<Real>>();
    world.init_resource::<ViewShots>();
    world.init_resource::<ClientConsole>();
    world.insert_resource(CameraRig::new(CameraRig::DEFAULT, Vec2::ZERO, None));
    let resolution = WindowResolution::new(1600, 1200).with_scale_factor_override(2.0);
    let window = Window {
        resolution,
        ..Window::default()
    };
    world.spawn((window, PrimaryWindow));
    let computed = ComputedCameraValues {
        clip_from_view: Mat4::from_cols_array_2d(&[
            [1.0 / 400.0, 0.0, 0.0, 0.0],
            [0.0, 1.0 / 300.0, 0.0, 0.0],
            [0.0, 0.0, 1.0 / 1000.0, 0.0],
            [0.0, 0.0, 1.0, 1.0],
        ]),
        target_info: Some(RenderTargetInfo {
            physical_size: UVec2::new(1600, 1200),
            scale_factor: 2.0,
        }),
        ..ComputedCameraValues::default()
    };
    let camera = Camera {
        computed,
        ..Camera::default()
    };
    world.spawn((Camera3d::default(), camera, GlobalTransform::IDENTITY));
    world
}

/// A unit drawn in `world` by a root at `at` whose bounds reach `half` each way: its id.
fn drawn(world: &mut World, ids: &mut IdAllocator, at: Vec3, half: Vec3) -> u64 {
    let id = ids.allocate();
    let unit = world.spawn(id).id();
    let bounds = Aabb {
        center: Vec3::ZERO.into(),
        half_extents: half.into(),
    };
    let place = GlobalTransform::from_translation(at);
    world.spawn((DrawingOf(unit), place, bounds));
    StableNumber::from(id).get()
}

/// The rectangle of the window's frame `region` names, with no screenshot before it.
fn region(world: &mut World, region: ShotRegion) -> Result<URect, ConsoleRefusal> {
    fn asked(
        In(region): In<ShotRegion>,
        reads: ViewReads<'_, '_>,
    ) -> Result<URect, ConsoleRefusal> {
        reads.region(&region, None)
    }
    world.run_system_cached_with(asked, region).unwrap()
}

#[test]
fn a_region_of_units_is_the_box_round_their_corners_on_the_screen_in_whole_pixels() {
    let mut world = console_world();
    let mut ids = IdAllocator::default();
    // One unit shows from point (409.25, 277.75) to (411.25, 281.75), the other from
    // (299.25, 349.75) to (300.25, 350.75): at 2 pixels a point, from pixel (598.5, 555.5) to
    // (822.5, 701.5), and 16 pixels round them, rounded out, (582, 539) to (839, 718).
    let near = drawn(
        &mut world,
        &mut ids,
        Vec3::new(10.25, 20.25, -10.0),
        Vec3::new(1.0, 2.0, 3.0),
    );
    let far = drawn(
        &mut world,
        &mut ids,
        Vec3::new(-100.25, -50.25, -20.0),
        Vec3::splat(0.5),
    );
    let both = ShotRegion::Units {
        ids: vec![near, far],
    };
    assert_eq!(region(&mut world, both), Ok(URect::new(582, 539, 839, 718)));
    // The near one alone: (818.5, 555.5) to (822.5, 563.5), and its margin.
    let alone = ShotRegion::Units { ids: vec![near] };
    assert_eq!(
        region(&mut world, alone),
        Ok(URect::new(802, 539, 839, 580))
    );
    // A unit the client draws none of, and one behind the camera, show no corner.
    let behind = drawn(&mut world, &mut ids, Vec3::Z * 10.0, Vec3::ONE);
    for unseen in [behind, 999] {
        let unseen = ShotRegion::Units { ids: vec![unseen] };
        assert_eq!(region(&mut world, unseen), Err(ConsoleRefusal::OffScreen));
    }
    // The whole window is its frame's pixels, and a rectangle of a screenshot needs one.
    let window = URect::new(0, 0, 1600, 1200);
    assert_eq!(region(&mut world, ShotRegion::Window), Ok(window));
    let pixels = ShotRegion::Pixels {
        x: 0,
        y: 0,
        width: 4,
        height: 4,
    };
    assert_eq!(region(&mut world, pixels), Err(ConsoleRefusal::NoShot));
}

#[test]
fn a_screenshot_whose_frame_is_late_is_refused_past_its_second() {
    let mut world = console_world();
    let ask = ViewAsk::Screenshot(ShotAsk {
        region: ShotRegion::Window,
    });
    let id = RequestId(7);
    world
        .resource_mut::<ClientConsole>()
        .ask_view(ViewRequest { id, ask });
    let answered = |world: &mut World, later: Duration| {
        world.resource_mut::<Time<Real>>().advance_by(later);
        world.run_system_cached(ViewConsolePlugin::answer).unwrap();
        let mut replies = Vec::new();
        world
            .resource_mut::<ClientConsole>()
            .take_replies(&mut replies);
        let waiting = world.resource::<ViewShots>().pending.len();
        (replies, waiting)
    };
    // It waits for its frame through its second, and is refused past it, on no tick.
    assert_eq!(answered(&mut world, Duration::ZERO), (vec![], 1));
    assert_eq!(answered(&mut world, FRAME_WAIT), (vec![], 1));
    let refused = Reply {
        id,
        tick: None,
        answer: ConsoleAnswer::Refused(ConsoleRefusal::NoFrame),
    };
    let late = (vec![refused], 0);
    assert_eq!(answered(&mut world, Duration::from_millis(1)), late);
}
