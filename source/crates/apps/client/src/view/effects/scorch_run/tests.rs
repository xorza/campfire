use campfire_client_files::{GroundQuad, ScorchCell, TerrainQuads};
use campfire_math::Num;
use campfire_units::HeightGrid;
use campfire_values::PackagePath;

use super::*;

const SEED: u64 = 7;

/// Marks of two cells, the first the texture's top left quarter, its `v` running down as `z`
/// runs up; at most two at once, 0.5 m up, over `vertices` vertices.
fn marks(vertices: u32) -> ScorchMarks {
    ScorchMarks {
        texture: PackagePath::parse("client/textures/scorch.ktx2").unwrap(),
        cells: vec![
            ScorchCell {
                low: [0.0, 0.25],
                high: [0.25, 0.0],
            },
            ScorchCell {
                low: [0.5, 0.75],
                high: [0.75, 0.5],
            },
        ],
        most: 2,
        vertices,
        lift: 0.5,
    }
}

const fn scorch(radius: f32, first: u8, last: u8) -> ListScorch {
    ListScorch {
        radius,
        first,
        last,
    }
}

/// 3 × 3 samples 10 m apart from the origin, each 16 steps of 0.625 m, 10 m, up, but the sample
/// [2, 2] at 0; the cell [1, 0] split from its corner 1 to 3.
fn ground() -> GroundHeights {
    let mut samples = vec![16; 9];
    samples[8] = 0;
    let grid = HeightGrid::new(
        [Num::int(0), Num::int(0)],
        Num::int(10),
        Num::from_bits(5 << (Num::FRAC_BITS - 3)),
        3,
        samples,
    )
    .unwrap();
    let quads = TerrainQuads {
        columns: 3,
        ground: [false, true, false, false]
            .into_iter()
            .map(|flip| GroundQuad {
                uv: [Vec2::ZERO; 4],
                flip,
            })
            .collect(),
        overlays: Vec::new(),
    };
    GroundHeights::of(grid, Some(&quads))
}

#[test]
fn a_scorch_takes_a_drawn_cell_and_the_oldest_goes_past_the_most() {
    let mut run = ScorchRun::new(marks(100), SEED);
    run.add(scorch(5.0, 1, 1), Vec3::new(1.0, 9.0, 2.0));
    run.add(scorch(6.0, 0, 1), Vec3::new(3.0, 0.0, 4.0));
    // The second draws its cell of two from the dice, the first's one drawing none.
    let mut dice = ViewDice::new(SEED);
    dice.below(NonZeroUsize::new(1).unwrap());
    let drawn = dice.below(NonZeroUsize::new(2).unwrap());
    assert_eq!(
        run.scorches,
        [
            Scorch {
                at: Vec2::new(1.0, 2.0),
                radius: 5.0,
                cell: 1,
            },
            Scorch {
                at: Vec2::new(3.0, 4.0),
                radius: 6.0,
                cell: drawn,
            },
        ]
    );
    run.add(scorch(7.0, 0, 0), Vec3::new(5.0, 0.0, 6.0));
    let kept: Vec<f32> = run.scorches.iter().map(|scorch| scorch.radius).collect();
    assert_eq!(kept, [6.0, 7.0]);
}

#[test]
fn a_scorch_lies_over_the_ground_s_lattice_newest_first_within_the_most_vertices() {
    // On level ground at 0, a scorch of 5 at (10, 20) is its square's corners, 0.5 up, its cell's
    // quarter across them, in two triangles split from corner 0 to 2.
    let mut run = ScorchRun::new(marks(100), SEED);
    run.add(scorch(5.0, 0, 0), Vec3::new(10.0, 3.0, 20.0));
    run.build(None);
    let quads = run.quads_mut();
    assert_eq!(
        quads.positions,
        [
            [5.0, 0.5, 15.0],
            [15.0, 0.5, 15.0],
            [5.0, 0.5, 25.0],
            [15.0, 0.5, 25.0]
        ]
    );
    assert_eq!(
        quads.uvs,
        [[0.0, 0.25], [0.25, 0.25], [0.0, 0.0], [0.25, 0.0]]
    );
    assert_eq!(quads.colors, [[1.0; 4]; 4]);
    assert_eq!(quads.indices, [0, 3, 1, 0, 2, 3]);

    // Over the grid, a scorch of 5 at (10, 10) meets its four cells: the nine samples, 10.5 m up
    // but the last at 0.5. Its cell's texture runs on past its square: the sample at (0, 0),
    // half the square's side before it on each axis, takes `u` 0 − 0.25 · 0.5 = −0.125 and `v`
    // 0.25 + 0.25 · 0.5 = 0.375.
    let ground = ground();
    let mut run = ScorchRun::new(marks(12), SEED);
    run.add(scorch(5.0, 0, 0), Vec3::new(10.0, 0.0, 10.0));
    run.build(Some(&ground));
    let quads = run.quads_mut();
    let heights: Vec<f32> = quads.positions.iter().map(|point| point[1]).collect();
    assert_eq!(
        heights,
        [10.5, 10.5, 10.5, 10.5, 10.5, 10.5, 10.5, 10.5, 0.5]
    );
    assert_eq!(quads.positions[5], [20.0, 10.5, 10.0]);
    assert_eq!(quads.uvs[0], [-0.125, 0.375]);
    assert_eq!(quads.uvs[8], [0.375, -0.125]);
    // The cells by rows, the second split from its corner 1 to 3: its corners 1, 2, 5 and 4.
    assert_eq!(
        quads.indices,
        [
            0, 4, 1, 0, 3, 4, //
            1, 4, 2, 2, 4, 5, //
            3, 7, 4, 3, 6, 7, //
            4, 8, 5, 4, 7, 8,
        ]
    );

    // The newest goes first: a scorch of 2 at (20, 20) meets the last cell alone, its four
    // samples; then the older's nine pass the most of 12, which ends the writing.
    run.add(scorch(2.0, 0, 0), Vec3::new(20.0, 0.0, 20.0));
    run.build(Some(&ground));
    let quads = run.quads_mut();
    assert_eq!(quads.positions.len(), 4);
    assert_eq!(quads.positions[0], [10.0, 10.5, 10.0]);
    assert_eq!(quads.indices, [0, 3, 1, 0, 2, 3]);
    // A scorch wholly past the grid meets no cell of it and is passed over, the older written.
    let mut run = ScorchRun::new(marks(100), SEED);
    run.add(scorch(5.0, 0, 0), Vec3::new(10.0, 0.0, 10.0));
    run.add(scorch(5.0, 0, 0), Vec3::new(100.0, 0.0, 10.0));
    run.build(Some(&ground));
    assert_eq!(run.quads_mut().positions.len(), 9);
}
