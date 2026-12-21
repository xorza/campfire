use std::sync::Arc;

use bevy::app::{App, Update};
use campfire_client_files::GroundQuad;
use campfire_math::Num;
use campfire_units::{CellSplit, Ground, MapBook, MapSpace};

use super::*;

/// 3 × 3 samples 10 m apart, a step of 0.625 m, the first at `x = −10`, `z = −20`: the sample
/// `[u, v]` lies at `x = −10 + 10u`, `z = −20 + 10v`. Its heights, in steps and in meters:
///
/// ```text
/// v = 0:  0 16 32    0 10 20
/// v = 1:  0 16 32    0 10 20
/// v = 2:  0  0  0    0  0  0
/// ```
fn grid() -> HeightGrid {
    HeightGrid::new(
        [Num::int(-10), Num::int(-20)],
        Num::int(10),
        Num::from_bits(5 << (Num::FRAC_BITS - 3)),
        3,
        vec![0, 16, 32, 0, 16, 32, 0, 0, 0],
    )
    .unwrap()
}

/// The grid's four cells, those of `flipped` flipped.
fn quads(flipped: [bool; 4]) -> TerrainQuads {
    TerrainQuads {
        columns: 3,
        ground: flipped
            .into_iter()
            .map(|flip| GroundQuad {
                uv: [Vec2::ZERO; 4],
                flip,
            })
            .collect(),
        overlays: Vec::new(),
    }
}

#[test]
fn a_span_holds_the_samples_whose_cells_meet_a_rectangle_clamped_to_the_grid() {
    let heights = GroundHeights::of(grid(), Some(&quads([false, true, false, false])));
    // x from −7 to 3 lies from sample 0 (−10) to 2 (10); z from −20 to −15 from 0 (−20) to 1
    // (−10): a rectangle on a sample takes it alone on that side.
    let span = heights.span(Vec2::new(-7.0, -20.0), Vec2::new(3.0, -15.0));
    assert_eq!(
        span,
        GridSpan {
            columns: 0..3,
            rows: 0..2,
        }
    );
    let span = heights.span(Vec2::new(-10.0, -20.0), Vec2::new(-10.0, -10.0));
    assert_eq!(
        span,
        GridSpan {
            columns: 0..1,
            rows: 0..2,
        }
    );
    // Past the grid, the span clamps to its edge samples, one a side for a rectangle wholly off.
    let span = heights.span(Vec2::new(-100.0, 5.0), Vec2::new(100.0, 50.0));
    assert_eq!(
        span,
        GridSpan {
            columns: 0..3,
            rows: 2..3,
        }
    );
    // The sample [2, 0] stands at (10, 20 m, −20); [1, 2] at (0, 0, 0); cell 1 is flipped.
    assert_eq!(heights.point(2, 0), Vec3::new(10.0, 20.0, -20.0));
    assert_eq!(heights.point(1, 2), Vec3::new(0.0, 0.0, 0.0));
    assert!(heights.is_flipped(1, 0));
    assert!(!heights.is_flipped(0, 1));
}

#[test]
fn a_height_lies_on_the_triangle_its_cell_draws_and_the_grids_edge_runs_on_past_it() {
    let grid = grid();
    let unflipped = GroundHeights::of(grid.clone(), Some(&quads([false; 4])));
    let flipped = GroundHeights::of(grid.clone(), Some(&quads([false, false, true, true])));
    // Cell 2, of column 0 and row 1, has corners of 0, 10, 0 and 0 m. At (−5, −7.5), its
    // fractions 0.5 and 0.25: split from corner 0 to 2, the lower triangle, 0 + 0.5 · 10 +
    // 0.25 · (0 − 10) = 2.5; split from 1 to 3, the triangle of corner 0, 0 + 0.5 · 10 +
    // 0.25 · 0 = 5.
    assert_eq!(unflipped.at(-5.0, -7.5), 2.5);
    assert_eq!(flipped.at(-5.0, -7.5), 5.0);
    // Their triangles' normals: the lower rises 10 m along x and falls 10 m along z over the
    // cell's 10 m, (−1, 1, 1)/√3; that of corner 0 rises along x alone, (−1, 1, 0)/√2.
    let normal = |heights: &GroundHeights, expected: Vec3| {
        let normal = heights.normal(-5.0, -7.5);
        assert!(
            (normal - expected.normalize()).length() < 1e-6,
            "{normal:?}"
        );
    };
    normal(&unflipped, Vec3::new(-1.0, 1.0, 1.0));
    normal(&flipped, Vec3::new(-1.0, 1.0, 0.0));
    // At (−2.5, −2.5), fractions 0.75 and 0.75: on the diagonal from 0 to 2, 0 + 7.5 + 0.75
    // · (0 − 10) = 0; past the diagonal from 1 to 3, 0 + 0.25 · 0 + 0.25 · (10 − 0) = 2.5.
    assert_eq!(unflipped.at(-2.5, -2.5), 0.0);
    assert_eq!(flipped.at(-2.5, -2.5), 2.5);
    // With no terrain, each cell splits from corner 0 to 2.
    assert_eq!(GroundHeights::of(grid, None), unflipped);
    // On a sample, its height: `[1, 1]`, at (0, −10), 10 m.
    assert_eq!(flipped.at(0.0, -10.0), 10.0);
    // Past the grid, the nearest point of its edge: east of it at `v = 1.5`, halfway from
    // `[2, 1]`'s 20 m to `[2, 2]`'s 0, on either split; beyond a corner, the corner's sample.
    assert_eq!(unflipped.at(100.0, -5.0), 10.0);
    assert_eq!(flipped.at(100.0, -5.0), 10.0);
    assert_eq!(unflipped.at(100.0, -100.0), 20.0);
    assert_eq!(unflipped.at(-100.0, 100.0), 0.0);
}

#[test]
fn a_ray_meets_the_ground_where_it_first_falls_below_it() {
    let grid = grid();
    let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
    for flips in [[false; 4], [false, true, true, false]] {
        let heights = GroundHeights::of(grid.clone(), Some(&quads(flips)));
        // Straight down, the height beneath.
        let hit = heights
            .hit(Vec3::new(-5.0, 100.0, -7.5), Vec3::NEG_Y)
            .unwrap();
        assert_eq!((hit.x, hit.z), (-5.0, -7.5));
        assert!(close(hit.y, heights.at(-5.0, -7.5)), "{hit}");
        // Slanting across cells, their diagonals and the grid's edge: on the ground, and
        // every point before it above it.
        for (origin, direction) in [
            (Vec3::new(-25.0, 40.0, -25.0), Vec3::new(0.7, -1.0, 0.9)),
            (Vec3::new(30.0, 30.0, 10.0), Vec3::new(-1.0, -0.6, -0.8)),
        ] {
            let hit = heights.hit(origin, direction).unwrap();
            assert!(close(hit.y, heights.at(hit.x, hit.z)), "{hit}");
            let reach = (hit - origin).length() / direction.length();
            for at in 0..1000 {
                #[expect(clippy::cast_precision_loss, reason = "a small count")]
                let point = origin + direction * (reach * at as f32 / 1000.0);
                assert!(
                    point.y >= heights.at(point.x, point.z) - 1e-3,
                    "{point} below the ground before {hit}"
                );
            }
        }
        // Past the grid, its edge's height.
        let hit = heights
            .hit(Vec3::new(100.0, 50.0, -5.0), Vec3::NEG_Y)
            .unwrap();
        assert!(close(hit.y, 10.0), "{hit}");
        // A ray that rises, or runs level, never meets it.
        assert_eq!(heights.hit(Vec3::new(0.0, 50.0, 0.0), Vec3::Y), None);
        assert_eq!(heights.hit(Vec3::new(0.0, 50.0, 0.0), Vec3::X), None);
    }
}

/// 8 × 8 samples 10 m apart, a step of 1 m, the first at the origin: the sample `[u, v]` lies at
/// `x = 10u`, `z = 10v`, its height `(3u + 5v + 2) mod 7 × 4` m, from 0 to 24.
fn bumps() -> GroundHeights {
    let samples = (0..64).map(|at| (3 * (at % 8) + 5 * (at / 8) + 2) % 7 * 4);
    let grid = HeightGrid::new([Num::ZERO; 2], Num::int(10), Num::ONE, 8, samples.collect());
    GroundHeights::of(grid.unwrap(), None)
}

#[test]
fn a_ray_past_the_grid_meets_one_plane_however_far_it_runs() {
    let heights = bumps();
    let close = |hit: Vec3, expected: Vec3, within: f32| {
        assert!((hit - expected).length() < within, "{hit} for {expected}");
    };
    // A ray 10⁻⁷ below level, 20 m over the sample `[7, 3]`'s 12 m as it leaves the grid east
    // along that sample's row: it falls those 20 m in 2 × 10⁸ m, past the grid, where the ground
    // is that sample's height, and the walk crosses the grid's slots, not the cells of that run.
    let level = heights.hit(Vec3::new(35.0, 32.0, 30.0), Vec3::new(1.0, -1e-7, 0.0));
    close(level.unwrap(), Vec3::new(2e8, 12.0, 30.0), 64.0);
    assert!((level.unwrap().y - 12.0).abs() < 1e-3, "{level:?}");
    // East of the grid, between the rows of `[7, 1]`, 0 m, and `[7, 2]`, 20 m, the ground rises
    // 2 m a metre of z whatever the x. From (100, 50, 12) along (1, −1, 0.1), the ray's height
    // 50 − t meets the ground's 2 (2 + 0.1 t) at t = 46 / 1.2.
    let t = 46.0 / 1.2;
    let strip = heights.hit(Vec3::new(100.0, 50.0, 12.0), Vec3::new(1.0, -1.0, 0.1));
    close(
        strip.unwrap(),
        Vec3::new(100.0 + t, 50.0 - t, 12.0 + 0.1 * t),
        1e-3,
    );
    // Past the corner of `[7, 7]`, its 8 m: from 50 m, 42 m down the ray.
    let corner = heights.hit(Vec3::new(200.0, 50.0, 200.0), Vec3::new(1.0, -1.0, 1.0));
    close(corner.unwrap(), Vec3::new(242.0, 8.0, 242.0), 1e-3);
    // A ray whose fall no number holds never meets it.
    let least = heights.hit(Vec3::new(35.0, 32.0, 30.0), Vec3::new(1.0, -1e-44, 0.0));
    assert_eq!(least, None);
}

#[test]
fn a_ray_from_far_outside_hits_where_a_march_of_a_millimetre_does() {
    // From 1,000 m west of the grid and 300 m up, across its west edge and its cells' diagonals:
    // the first millimetre step at or below the ground lies within 2 mm of the hit.
    let heights = bumps();
    let origin = Vec3::new(-1000.0, 300.0, 33.0);
    let direction = Vec3::new(1035.0, -290.0, 4.0).normalize();
    let hit = heights.hit(origin, direction).unwrap();
    let reach = (hit - origin).length();
    #[expect(clippy::cast_precision_loss, reason = "a count far below 2²⁴")]
    let marched = (0..2_000_000).map(|step| step as f32 * 1e-3).find(|&t| {
        let at = origin + direction * t;
        at.y <= heights.at(at.x, at.z)
    });
    let marched = marched.unwrap();
    assert!((marched - reach).abs() < 2e-3, "{marched} for {reach}");
    // It lands on the grid, past its west edge.
    assert!((0.0..70.0).contains(&hit.x), "{hit}");
}

#[test]
fn the_heights_follow_the_match_ground_as_it_changes() {
    // With no match ground the heights stay the grid's. They follow one whose 32s stand at 8: its
    // highest the 16s' 10 m, and the ground at (10, −20) 8 · 0.625 = 5 m; a frame where the
    // ground did not change leaves them.
    let mut app = App::new();
    app.insert_resource(GroundHeights::of(grid(), None));
    app.add_systems(Update, GroundHeights::follow);
    app.update();
    assert_eq!(app.world().resource::<GroundHeights>().highest, 20.0);
    let lower = |samples: Vec<u8>| {
        let grid = HeightGrid::new(
            [Num::int(-10), Num::int(-20)],
            Num::int(10),
            Num::from_bits(5 << (Num::FRAC_BITS - 3)),
            3,
            samples,
        )
        .unwrap();
        let space = Arc::new(MapSpace::Planar(
            Ground::new(grid, CellSplit::ZeroTwo, None).unwrap(),
        ));
        MatchGround::of(&MapBook {
            space,
            ..MapBook::default()
        })
    };
    app.insert_resource(lower(vec![0, 16, 8, 0, 16, 8, 0, 0, 0]));
    app.update();
    let heights = app.world().resource::<GroundHeights>();
    assert_eq!(heights.grid.samples(), [0, 16, 8, 0, 16, 8, 0, 0, 0]);
    assert_eq!([heights.lowest, heights.highest], [0.0, 10.0]);
    assert_eq!(heights.at(10.0, -20.0), 5.0);
    app.update();
    assert_eq!(app.world().resource::<GroundHeights>().highest, 10.0);
}
