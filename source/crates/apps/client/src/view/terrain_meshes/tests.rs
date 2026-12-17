use bevy::math::UVec2;
use bevy::render::render_resource::TextureFormat;
use campfire_client_files::{
    DecalVertex, GroundQuad, MapLight, MapLights, Overlay, TerrainFileFields, TerrainQuads,
    TerrainSurface, TerrainTexture,
};
use campfire_math::Num;

use super::*;

/// 3 × 3 samples 10 m apart, a step of 0.625 m, the first at `x = −10`, `z = −20`: so the
/// sample `[column, row]` lies at `x = −10 + 10 · column`, `z = −20 + 10 · row`. Its heights,
/// in steps and in meters:
///
/// ```text
/// row 0:  0 16 32    0 10 20
/// row 1:  0 16 32    0 10 20
/// row 2:  0  0  0    0  0  0
/// ```
fn grid() -> HeightGrid {
    HeightGrid::new(
        [Num::from_int(-10).unwrap(), Num::from_int(-20).unwrap()],
        Num::from_int(10).unwrap(),
        Num::from_bits(10 << (Num::FRAC_BITS - 4)),
        3,
        vec![0, 16, 32, 0, 16, 32, 0, 0, 0],
    )
    .unwrap()
}

/// The ground of the grid's four cells, cell 3 flipped, an overlay over cell 3, and a decal
/// triangle; a texture of 64 × 32 texels.
fn file() -> TerrainFile {
    let square = |corner: Vec2| {
        [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y].map(|offset| corner + 16.0 * offset)
    };
    let ground = [
        Vec2::ZERO,
        Vec2::new(16.0, 0.0),
        Vec2::new(0.0, 16.0),
        Vec2::splat(16.0),
    ]
    .into_iter()
    .enumerate()
    .map(|(cell, corner)| GroundQuad {
        uv: square(corner),
        flip: cell == 3,
    })
    .collect();
    let quads = TerrainQuads {
        columns: 3,
        ground,
        overlays: vec![Overlay {
            cell: 3,
            uv: square(Vec2::new(32.0, 16.0)),
            alpha: [0, 255, 51, 0],
            flip: false,
        }],
    };
    // Near the samples [0, 0], [1, 1] at a tie on both axes, and [2, 2] past the grid.
    let decals = TerrainDecals {
        vertices: [
            ([-6.0, 3.0, -20.0], [16.0, 8.0]),
            ([-5.0, 3.0, -15.0], [32.0, 8.0]),
            ([14.0, 3.0, 40.0], [32.0, 16.0]),
        ]
        .map(|(position, uv)| DecalVertex {
            position: Vec3::from_array(position),
            uv: Vec2::from_array(uv),
        })
        .to_vec(),
        triangles: vec![[0, 2, 1]],
    };
    let texture = TerrainTexture {
        size: UVec2::new(64, 32),
        levels: 1,
        copies: Vec::new(),
        wraps: Vec::new(),
    };
    let surface = TerrainSurface {
        metallic: 0.0,
        roughness: 1.0,
        specular: 0.0,
    };
    // Ambient 0.25 and a sun of 0.5 straight down.
    let sun = MapLight {
        color: [0.5; 3],
        direction: Vec3::NEG_Y,
    };
    TerrainFile::new(TerrainFileFields {
        quads,
        decals,
        texture,
        surface,
        lights: MapLights::new([0.25; 3], [sun]).unwrap(),
        water: Vec::new(),
    })
    .unwrap()
}

fn close(found: Vec3, expected: Vec3) -> bool {
    // A normal is a square root's quotient, which an f32 rounds.
    found.abs_diff_eq(expected, 1e-6)
}

#[test]
fn a_quad_lies_on_its_cell_s_samples_with_their_normals_its_coordinates_and_its_diagonal() {
    let meshes = TerrainMeshes::of(&file(), &grid());
    let ground = &meshes.ground;
    assert_eq!(ground.positions.len(), 16);
    // Cell 0's corners: the samples [0, 0], [1, 0], [1, 1] and [0, 1].
    assert_eq!(
        ground.positions[..4],
        [
            Vec3::new(-10.0, 0.0, -20.0),
            Vec3::new(0.0, 10.0, -20.0),
            Vec3::new(0.0, 10.0, -10.0),
            Vec3::new(-10.0, 0.0, -10.0)
        ]
    );
    // Its coordinates, texels over 64 × 32: 16 is 0.25 across and 0.5 down.
    assert_eq!(
        ground.uvs[..4],
        [
            Vec2::ZERO,
            Vec2::new(0.25, 0.0),
            Vec2::new(0.25, 0.5),
            Vec2::new(0.0, 0.5)
        ]
    );
    // [0, 0]: east 10 m over the one cell to [1, 0], the edge clamping the west; south level.
    // So the slopes are 1 and 0, and the normal (−1, 1, 0) / √2.
    let half = std::f32::consts::FRAC_1_SQRT_2;
    assert!(close(ground.normals[0], Vec3::new(-half, half, 0.0)));
    // Each corner's coordinates in the light's image, its sample's texel's center of 3 × 3.
    let [sixth, half_way] = [1.0 / 6.0, 0.5];
    assert_eq!(
        ground.light_uvs[..4],
        [
            Vec2::splat(sixth),
            Vec2::new(half_way, sixth),
            Vec2::splat(half_way),
            Vec2::new(sixth, half_way)
        ]
    );
    // [1, 0]: 20 m over the two cells; [1, 1]: 20 m up east over two, and 10 m down south
    // over two: (−1, 1, 0.5) / 1.5.
    assert!(close(ground.normals[1], Vec3::new(-half, half, 0.0)));
    assert!(close(
        ground.normals[2],
        Vec3::new(-2.0 / 3.0, 2.0 / 3.0, 1.0 / 3.0)
    ));
    // Cell 3's corners: [1, 1], [2, 1], [2, 2] and [1, 2]. [2, 1]: 10 m up east over one
    // cell, 20 m down south over two: (−1, 1, 1) / √3; [2, 2]: level east, 20 m down over
    // one: (0, 1, 2) / √5; [1, 2]: level east, 10 m down over one: (0, 1, 1) / √2.
    let third = 1.0 / 3.0_f32.sqrt();
    let fifth = 1.0 / 5.0_f32.sqrt();
    assert!(close(ground.normals[13], Vec3::new(-third, third, third)));
    assert!(close(
        ground.normals[14],
        Vec3::new(0.0, fifth, 2.0 * fifth)
    ));
    assert!(close(ground.normals[15], Vec3::new(0.0, half, half)));
    assert_eq!(ground.positions[14], Vec3::new(10.0, 0.0, 0.0));
    // Cell 0 meets on its corners 0 and 2, cell 3, flipped, on 1 and 3.
    assert_eq!(ground.indices[..6], [0, 2, 1, 0, 3, 2]);
    assert_eq!(ground.indices[18..], [12, 15, 13, 13, 15, 14]);
    // Every triangle faces up.
    for triangle in ground.indices.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|at| ground.positions[at as usize]);
        assert!((b - a).cross(c - a).y > 0.0, "{triangle:?}");
    }
    assert!(ground.colors.is_empty());
    // The overlay lies on cell 3, of its own coordinates and alpha, 51 / 255 = 0.2.
    let overlay = &meshes.overlay;
    assert_eq!(overlay.positions[..4], ground.positions[12..]);
    assert_eq!(overlay.normals[..4], ground.normals[12..]);
    assert_eq!(overlay.uvs[0], Vec2::splat(0.5));
    assert_eq!(overlay.uvs[2], Vec2::new(0.75, 1.0));
    assert_eq!(
        overlay
            .colors
            .iter()
            .map(|color| color.w)
            .collect::<Vec<_>>(),
        [0.0, 1.0, 0.2, 0.0, 1.0, 1.0, 1.0]
    );
    // The decal after the overlay, its indices past the overlay's four vertices. Its first
    // vertex lies 0.4 cells east of [0, 0]; its second half a cell from [0, 0] on both axes, so
    // [1, 1]; its third 2.4 cells east and 6 south, so [2, 2], the grid's last.
    assert_eq!(overlay.indices, [0, 2, 1, 0, 3, 2, 4, 6, 5]);
    assert_eq!(overlay.positions[4], Vec3::new(-6.0, 3.0, -20.0));
    assert_eq!(overlay.normals[4], ground.normals[0]);
    assert_eq!(overlay.normals[5], ground.normals[2]);
    assert_eq!(overlay.normals[6], ground.normals[14]);
    assert_eq!(
        overlay.light_uvs[4..],
        [
            Vec2::splat(sixth),
            Vec2::splat(half_way),
            Vec2::splat(5.0 / 6.0)
        ]
    );
    // The light at [0, 0], of the normal (−1, 1, 0) / √2, its sun's share 1 / √2:
    // 0.25 + 0.5 / √2 = 0.6036, 153.9 of 255, truncated to 153; at [0, 2], level, 0.75, 191.
    let image = meshes.light.into_image();
    let texels = image.data.unwrap();
    assert_eq!(texels[..4], [153, 153, 153, 255]);
    assert_eq!(texels[24..28], [191, 191, 191, 255]);
    assert_eq!(
        overlay.uvs[4..],
        [
            Vec2::new(0.25, 0.25),
            Vec2::new(0.5, 0.25),
            Vec2::new(0.5, 0.5)
        ]
    );
}

#[test]
fn a_sample_is_lit_by_the_ambient_and_each_lights_share_held_to_1() {
    // Ambient 0.25 and a sun of 0.5, 0.75 and 1 straight down, and one of 1 from +x going -x
    // at half its length. A sample facing up: 0.25 + 1 · (0.5, 0.75, 1) and none of the side
    // light, held to (0.75, 1, 1) → (191, 255, 255), 0.75 · 255 = 191.25 truncated. One facing
    // +x: the sun's share 0, the side light's 0.5, (0.75, 0.75, 0.75) → 191 each. One facing
    // down: the ambient alone, 0.25 · 255 = 63.75 → 63.
    let lights = MapLights::new(
        [0.25; 3],
        [
            MapLight {
                color: [0.5, 0.75, 1.0],
                direction: Vec3::NEG_Y,
            },
            MapLight {
                color: [1.0; 3],
                direction: Vec3::new(-0.5, 0.0, 0.0),
            },
        ],
    )
    .unwrap();
    let texels = |normals: &[Vec3], columns, lights: &MapLights| {
        let image = GroundLight::of(normals, columns, lights).into_image();
        ([image.width(), image.height()], image.data.unwrap())
    };
    let (size, light) = texels(&[Vec3::Y, Vec3::X, Vec3::NEG_Y, Vec3::Y], 2, &lights);
    assert_eq!(size, [2, 2]);
    assert_eq!(
        light,
        [
            [191, 255, 255, 255],
            [191, 191, 191, 255],
            [63, 63, 63, 255],
            [191, 255, 255, 255]
        ]
        .as_flattened()
    );
    // A sun twice as long: its share of 2 is held to 1 before its color, 0.25 + 0.5 = 0.75 →
    // 191, not 0.25 + 1 → 255.
    let long = MapLights::new(
        [0.25; 3],
        [MapLight {
            color: [0.5; 3],
            direction: Vec3::new(0.0, -2.0, 0.0),
        }],
    )
    .unwrap();
    assert_eq!(texels(&[Vec3::Y], 1, &long).1, [191, 191, 191, 255]);
    // The sample of column 1 and row 0 of 2 × 2 lies at its texel's center.
    assert_eq!(GroundLight::at(2, 2, 1, 0), Vec2::new(0.75, 0.25));
    let image = GroundLight::of(&[Vec3::Y; 6], 3, &lights).into_image();
    assert_eq!([image.width(), image.height()], [3, 2]);
    assert_eq!(
        image.texture_descriptor.format,
        TextureFormat::Rgba8UnormSrgb
    );
}
