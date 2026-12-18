use campfire_client_files::MapWeatherFields;
use campfire_math::Num;
use campfire_values::PackagePath;

use super::*;

/// A weather of a box of 4 m, columns 1 m apart, falling 2 m a second, of a size of a half, of
/// up to 64 pixels, and of a sway of `sway_m`.
fn weather(sway_m: Num) -> MapWeather {
    MapWeather::new(MapWeatherFields {
        texture: PackagePath::parse("client/textures/snow.ktx2").unwrap(),
        side_m: Num::int(4),
        spacing_m: Num::ONE,
        speed_m_per_s: Num::int(2),
        sway_m,
        sway_per_m: [Num::QUARTER, Num::HALF],
        size: Num::HALF,
        size_px: [Num::ZERO, Num::int(64)],
    })
    .unwrap()
}

/// Its fall, each column of the tile starting at none but the column 1 of the row 0, at 1 m.
fn tiled(sway_m: Num) -> WeatherFall {
    let mut fall = WeatherFall::of(&weather(sway_m), Handle::default());
    fall.starts = vec![0.0; TILE * TILE];
    fall.starts[1] = 1.0;
    fall
}

/// The view of an eye 10 m up over the middle, looking straight down, its right `x` and its up
/// `−z`, of Bevy's default projection, 45° high, on a view of 100 pixels, at `elapsed_s`.
fn view(elapsed_s: f64) -> FallView {
    let eye = Transform::from_xyz(0.0, 10.0, 0.0).looking_to(Vec3::NEG_Y, Vec3::NEG_Z);
    FallView {
        eye,
        pixels: PixelScale::of(eye, &Projection::default(), 100.0),
        height_px: 100.0,
        elapsed_s,
    }
}

fn close(found: [f32; 3], expected: [f32; 3]) -> bool {
    // A sine and a tangent round in an f32.
    Vec3::from(found).abs_diff_eq(Vec3::from(expected), 1e-5)
}

#[test]
fn a_weather_falls_in_columns_of_its_tile_about_the_eye() {
    // A side of 4 m at 1 m: 2 columns each way of the middle, so 4 × 4 flakes; each start within
    // the box.
    let drawn = WeatherFall::of(&weather(Num::ZERO), Handle::default());
    assert_eq!(drawn.fall.half_columns, 2);
    assert_eq!(drawn.starts.len(), 4096);
    assert!(
        drawn
            .starts
            .iter()
            .all(|&start| (0.0..4.0).contains(&start))
    );
    // At the start: fallen 0 s of the fall, and the eye's 10 m is 2 m past two sides, so each
    // flake falls 2 m past its start from the box's top at 12 m: a start of none at 10 m, on the
    // eye's plane, not drawn; column 1's of 1 m at 9 m, 1 m before the eye.
    let mut fall = tiled(Num::ZERO);
    fall.lay(view(0.0));
    assert_eq!(fall.quads.positions.len(), 4);
    // Its distance from the eye √2 m, so 100 · 0.5 / √2 = 35.36 pixels; a pixel 1 m before the
    // eye spans 2 · tan(22.5°) / 100 = 0.008284 m, so its side is 0.2929 m, half 0.1464 m,
    // its top left a half side to the left, `−x`, and up, `−z`.
    let half = 0.5 * 2.0 * 0.5 * std::f32::consts::FRAC_PI_8.tan() / std::f32::consts::SQRT_2;
    assert!(close(fall.quads.positions[0], [1.0 - half, 9.0, -half]));
    assert!(close(fall.quads.positions[2], [1.0 + half, 9.0, half]));
    assert_eq!(fall.quads.uvs[..2], [[0.0, 0.0], [0.0, 1.0]]);
    assert_eq!(fall.quads.colors, [[1.0; 4]; 4]);
    assert_eq!(fall.quads.indices, [0, 1, 2, 0, 2, 3]);
    // At 2.5 s, half a second into a fall of 2 s: fallen 1 m and the eye's 2 m, so the starts
    // of none at 9 m, all 15 drawn, and column 1's at 12 m, behind the eye.
    fall.lay(view(2.5));
    assert_eq!(fall.quads.positions.len(), 60);
    let heights: Vec<f32> = fall.quads.positions.iter().map(|point| point[1]).collect();
    assert!(heights.iter().all(|&height| height == 9.0));
    // The middle's column, of 0 m, the third of the first row of −2 m, its flake at 0 m and
    // −2 m.
    let middle = &fall.quads.positions[8..12];
    let center = middle.iter().map(|&point| Vec3::from(point)).sum::<Vec3>() / 4.0;
    assert!(close(center.to_array(), [0.0, 9.0, -2.0]));
    // Its most of 20 pixels holds its 35.36: a half side of 10 · 0.008284 m.
    let mut held = tiled(Num::ZERO);
    held.fall.size_px[1] = 20.0;
    held.lay(view(0.0));
    let half = 10.0 * 2.0 * std::f32::consts::FRAC_PI_8.tan() / 100.0;
    assert!(close(held.quads.positions[0], [1.0 - half, 9.0, -half]));
    // And its least of 40 lifts it: a half side of 20 · 0.008284 m.
    held.fall.size_px = [40.0, 64.0];
    held.lay(view(0.0));
    let half = 20.0 * 2.0 * std::f32::consts::FRAC_PI_8.tan() / 100.0;
    assert!(close(held.quads.positions[0], [1.0 - half, 9.0, -half]));
}

#[test]
fn a_flake_sways_by_the_sine_of_its_height_past_its_column() {
    // A sway of 0.5 m: column 1's flake at 9 m along `x` by 0.5 · sin(9 · 0.25 + 1) =
    // 0.5 · sin(3.25) = −0.05410 m, along `z` by 0.5 · sin(9 · 0.5 + 0) = 0.5 · sin(4.5) =
    // −0.48877 m.
    let mut fall = tiled(Num::HALF);
    fall.lay(view(0.0));
    let center = fall.quads.positions[..4]
        .iter()
        .map(|&point| Vec3::from(point))
        .sum::<Vec3>()
        / 4.0;
    assert!(close(center.to_array(), [1.0 - 0.054_098, 9.0, -0.488_765]));
}
