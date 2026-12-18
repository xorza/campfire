use campfire_codec::{Binary, BinaryError};

use super::*;
use crate::map_lights::MapLight;
use crate::water_surface::WaterVertex;

/// A grid of 3 × 2 samples, two cells, with an overlay over the second and a decal triangle; a
/// texture of 8 × 8 texels at two levels, of one copy and its border; and a flowing water
/// surface of one triangle.
fn fields() -> TerrainFileFields {
    let quad = |[left, right]: [f32; 2], flip: bool| GroundQuad {
        uv: [
            Vec2::new(left, 0.0),
            Vec2::new(right, 0.0),
            Vec2::new(right, 1.0),
            Vec2::new(left, 1.0),
        ],
        flip,
    };
    let quads = TerrainQuads {
        columns: 3,
        ground: vec![quad([0.0, 1.0], false), quad([2.0, 3.0], true)],
        overlays: vec![Overlay {
            cell: 1,
            uv: [Vec2::new(4.0, 2.0); 4],
            alpha: [0, 255, 255, 0],
            flip: false,
        }],
    };
    let texture = TerrainTexture {
        size: UVec2::new(8, 8),
        levels: 2,
        copies: vec![TextureCopy {
            texture: PackagePath::parse("client/textures/sand.ktx2").unwrap(),
            from: UVec2::new(0, 2),
            to: UVec2::new(2, 2),
            size: UVec2::new(4, 2),
        }],
        wraps: vec![BorderWrap {
            at: UVec2::new(2, 2),
            size: UVec2::new(4, 2),
            border: 2,
        }],
    };
    let surface = TerrainSurface {
        metallic: 0.0,
        roughness: 1.0,
        specular: 0.0,
    };
    let decals = TerrainDecals {
        vertices: [([0.0, 0.0], 0.0), ([10.0, 0.0], 1.0), ([10.0, 10.0], 1.0)]
            .map(|([x, z], u)| DecalVertex {
                position: Vec3::new(x, 1.0, z),
                uv: Vec2::new(u, 2.0),
            })
            .to_vec(),
        triangles: vec![[0, 2, 1]],
    };
    let water = WaterSurface {
        texture: Some(PackagePath::parse("client/textures/water.ktx2").unwrap()),
        color: [0.5, 0.75, 1.0],
        flow: Vec2::new(0.0, -0.06),
        vertices: [([0.0, 0.0], 0.0), ([10.0, 0.0], 0.5), ([10.0, 10.0], 1.0)]
            .map(|([x, z], opacity)| WaterVertex {
                position: Vec3::new(x, 7.0, z),
                uv: Vec2::new(x, z),
                opacity,
            })
            .to_vec(),
        triangles: vec![[0, 2, 1]],
    };
    TerrainFileFields {
        quads,
        decals,
        texture,
        surface,
        lights: MapLights::new(
            [0.25, 0.25, 0.25],
            [MapLight {
                color: [0.75, 0.75, 0.5],
                direction: Vec3::new(1.0, -1.0, 0.0),
            }],
        )
        .unwrap(),
        water: vec![water],
    }
}

#[test]
fn a_terrain_reads_back_what_it_writes_and_each_flaw_is_refused() {
    let file = TerrainFile::new(fields()).unwrap();
    let read: TerrainFile = Binary::decode(&Binary::encode(&file)).unwrap();
    assert_eq!(read, file);
    // Its two cells are those of a grid of 3 × 2 samples, not of 3 × 3 or of 2 × 2.
    assert!(file.quads().fits(3, 2));
    assert!(!file.quads().fits(3, 3));
    assert!(!file.quads().fits(2, 2));
    assert!(!file.quads().fits(0, 5));
    assert!(!file.quads().fits(5, 0));
    let refused = |change: fn(&mut TerrainFileFields)| {
        let mut fields = fields();
        change(&mut fields);
        TerrainFile::new(fields).unwrap_err()
    };
    // A grid of one column has no cell; three quads fill no whole rows of two cells.
    assert_eq!(refused(|f| f.quads.columns = 1), TerrainFileError::Shape);
    assert_eq!(
        refused(|f| f.quads.ground.push(f.quads.ground[0])),
        TerrainFileError::Shape
    );
    assert_eq!(refused(|f| f.quads.ground.clear()), TerrainFileError::Shape);
    // An overlay of cell 2, past the two.
    assert_eq!(
        refused(|f| f.quads.overlays[0].cell = 2),
        TerrainFileError::Cell(0)
    );
    assert_eq!(
        refused(|f| f.quads.overlays[0].uv[3].y = f32::NAN),
        TerrainFileError::Coordinate
    );
    assert_eq!(
        refused(|f| f.quads.ground[1].uv[0].x = f32::INFINITY),
        TerrainFileError::Coordinate
    );
    // A decal's coordinate or point not finite, and a triangle of its vertex 3, past the three.
    assert_eq!(
        refused(|f| f.decals.vertices[1].uv.y = f32::NAN),
        TerrainFileError::Coordinate
    );
    assert_eq!(
        refused(|f| f.decals.vertices[2].position.y = f32::INFINITY),
        TerrainFileError::Point
    );
    assert_eq!(
        refused(|f| f.decals.triangles[0][1] = 3),
        TerrainFileError::Triangle(0)
    );
    // A side past 8192 texels, the most a texture has, and the side of 8192 at once.
    assert_eq!(
        refused(|f| f.texture.size.x = TerrainTexture::MOST_SIDE + 1),
        TerrainFileError::TextureSize
    );
    assert_eq!(
        refused(|f| f.texture.size.y = u32::MAX),
        TerrainFileError::TextureSize
    );
    // No level; five levels of a side of 8, which halves to 1 at the fourth and 0 at the fifth.
    assert_eq!(refused(|f| f.texture.levels = 0), TerrainFileError::Texture);
    assert_eq!(refused(|f| f.texture.levels = 5), TerrainFileError::Texture);
    // A copy past the texture's 8 texels, of no texels, or of a place or a size off the even
    // texels the second level halves to; its source corner may be on any texel.
    assert_eq!(
        refused(|f| f.texture.copies[0].to.x = 6),
        TerrainFileError::Copy(0)
    );
    assert_eq!(
        refused(|f| f.texture.copies[0].size.y = 0),
        TerrainFileError::Copy(0)
    );
    assert_eq!(
        refused(|f| f.texture.copies[0].to.y = 1),
        TerrainFileError::Copy(0)
    );
    assert_eq!(
        refused(|f| f.texture.copies[0].size.x = 3),
        TerrainFileError::Copy(0)
    );
    let mut moved = fields();
    moved.texture.copies[0].from = UVec2::new(1, 3);
    assert!(TerrainFile::new(moved).is_ok());
    // A border past the texture's edge, wider than its rectangle, or off the even texels.
    assert_eq!(
        refused(|f| f.texture.wraps[0].at.x = 0),
        TerrainFileError::Wrap(0)
    );
    assert_eq!(
        refused(|f| f.texture.wraps[0].border = 4),
        TerrainFileError::Wrap(0)
    );
    assert_eq!(
        refused(|f| f.texture.wraps[0].border = 1),
        TerrainFileError::Wrap(0)
    );
    // A rectangle so wide that its border's end passes `u32`: 2³² − 2 + 2.
    assert_eq!(
        refused(|f| f.texture.wraps[0].size.x = u32::MAX - 1),
        TerrainFileError::Wrap(0)
    );
    // A factor past 1, or not a number.
    assert_eq!(
        refused(|f| f.surface.roughness = 1.5),
        TerrainFileError::Surface
    );
    assert_eq!(
        refused(|f| f.surface.specular = f32::NAN),
        TerrainFileError::Surface
    );
    // A water color past 1; an opacity past 1 or below 0, a flow or a point not finite; a
    // triangle of its vertex 3, past the three. An opacity of exactly 0 and 1 holds, as the
    // fixture's.
    assert_eq!(
        refused(|f| f.water[0].color[2] = 1.01),
        TerrainFileError::WaterColor
    );
    for change in [
        |f: &mut TerrainFileFields| f.water[0].vertices[2].opacity = 1.01,
        |f: &mut TerrainFileFields| f.water[0].vertices[0].opacity = -0.01,
        |f: &mut TerrainFileFields| f.water[0].flow.y = f32::NAN,
        |f: &mut TerrainFileFields| f.water[0].vertices[1].position.x = f32::INFINITY,
        |f: &mut TerrainFileFields| f.water[0].vertices[1].uv.x = f32::NAN,
    ] {
        assert_eq!(refused(change), TerrainFileError::WaterVertex);
    }
    assert_eq!(
        refused(|f| f.water[0].triangles[0][2] = 3),
        TerrainFileError::WaterTriangle(0)
    );
    // A file read is checked as one made is.
    let bytes = Binary::encode(&file);
    let mut bad = file;
    bad.fields.quads.overlays[0].cell = 9;
    assert_eq!(
        Binary::decode::<TerrainFile>(&Binary::encode(&bad)).err(),
        Some(BinaryError::REFUSED)
    );
    // A file is untrusted: each byte cut short is refused, and no flip of one panics.
    for at in 0..bytes.len() {
        let cut = Binary::decode::<TerrainFile>(&bytes[..at]);
        assert_eq!(
            cut.err(),
            Some(BinaryError::Truncated),
            "truncated to {at} bytes"
        );
        for flip in [0x01, 0x80, 0xFF] {
            let mut flawed = bytes.clone();
            flawed[at] ^= flip;
            Binary::decode::<TerrainFile>(&flawed).ok();
        }
    }
}
