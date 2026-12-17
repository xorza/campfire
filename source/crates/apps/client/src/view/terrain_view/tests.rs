use bevy::ecs::system::RunSystemOnce;
use bevy::math::{UVec2, Vec3};
use bevy::mesh::VertexAttributeValues;
use campfire_client_files::{
    GroundQuad, MapLight, MapLights, Overlay, TerrainDecals, TerrainFileFields, TerrainQuads,
    TerrainSurface, TerrainTexture, WaterVertex,
};
use campfire_math::Num;

use super::*;
use crate::view::client_data::terrain_image::TerrainImage;
use crate::view::file_material::Factors;

/// A terrain of the two cells of 3 × 2 samples 10 m apart, of a texture of 4 × 4 texels, with
/// `overlays` and the water's surfaces `water`; and its heights.
fn terrain(overlays: Vec<Overlay>, water: Vec<WaterSurface>) -> (TerrainFile, GroundHeights) {
    let step = Num::from_bits(5 << (Num::FRAC_BITS - 3));
    let grid = HeightGrid::new([Num::ZERO; 2], Num::int(10), step, 3, vec![0; 6]).unwrap();
    let ground = GroundQuad {
        uv: [Vec2::ZERO; 4],
        flip: false,
    };
    let fields = TerrainFileFields {
        quads: TerrainQuads {
            columns: 3,
            ground: vec![ground; 2],
            overlays,
        },
        decals: TerrainDecals::default(),
        texture: TerrainTexture {
            size: UVec2::splat(4),
            levels: 1,
            copies: Vec::new(),
            wraps: Vec::new(),
        },
        surface: TerrainSurface {
            metallic: 0.25,
            roughness: 0.5,
            specular: 0.5,
        },
        lights: MapLights::new(
            [0.0; 3],
            [MapLight {
                color: [1.0; 3],
                direction: Vec3::NEG_Y,
            }],
        )
        .unwrap(),
        water,
    };
    let file = TerrainFile::new(fields).unwrap();
    let heights = GroundHeights::of(grid, Some(file.quads()));
    (file, heights)
}

/// The world a terrain's draw runs in, of `load`.
fn world_of(load: ClientLoad) -> World {
    let mut world = World::new();
    world.init_resource::<Assets<Image>>();
    world.init_resource::<Assets<FileMaterial>>();
    world.init_resource::<Assets<Mesh>>();
    world.insert_resource(load);
    world
}

/// The meshes drawn in `world`, each with its material's reflectance, roughness and metallic.
fn drawn(world: &mut World) -> Vec<[f32; 3]> {
    let mut drawn = world.query::<(&Mesh3d, &MeshMaterial3d<FileMaterial>)>();
    let materials = world.resource::<Assets<FileMaterial>>();
    let meshes = world.resource::<Assets<Mesh>>();
    let surface = |(mesh, material): (&Mesh3d, &MeshMaterial3d<FileMaterial>)| {
        assert!(meshes.get(&mesh.0).is_some());
        let base = &materials.get(&material.0).unwrap().base;
        [base.reflectance, base.perceptual_roughness, base.metallic]
    };
    drawn.iter(world).map(surface).collect()
}

#[test]
fn the_start_draws_the_ground_of_the_terrain_kept_and_its_overlays_of_its_texture() {
    let overlay = Overlay {
        cell: 1,
        uv: [Vec2::ZERO; 4],
        alpha: [255; 4],
        flip: false,
    };
    // The surface of each: its reflectance half its specular factor.
    let surface = [0.25, 0.5, 0.25];
    for (overlays, meshes) in [(vec![], 1), (vec![overlay], 2)] {
        let (file, heights) = terrain(overlays, Vec::new());
        let image = TerrainImage::of_texels(UVec2::splat(4), [9, 8, 7, 255].repeat(16));
        let mut world = world_of(ClientLoad {
            terrain: Some(file),
            terrain_image: Some(image),
            ..ClientLoad::default()
        });
        world.insert_resource(heights);
        TerrainViewPlugin::draw(&mut world);
        // The ground, and one mesh of every overlay, each of the file's surface.
        assert_eq!(drawn(&mut world), vec![surface; meshes]);
        // The one texture, the start's, taken from its files, and the light baked at the 3 × 2
        // samples; and the minimap's ground of it.
        let images = world.resource::<Assets<Image>>();
        let mut sizes: Vec<_> = images.iter().map(|(_, image)| image.size()).collect();
        sizes.sort_by_key(UVec2::to_array);
        assert_eq!(sizes, [UVec2::new(3, 2), UVec2::splat(4)]);
        assert!(world.resource::<ClientLoad>().terrain_image.is_none());
        assert!(world.contains_resource::<MinimapGround>());
        // Heights that change, the first sample up a step of 0.625 m, lay the ground's mesh, and
        // the overlay's, again over them: their corners stand at 0 and 0.625 m.
        let heights = |world: &World| {
            let meshes = world.resource::<Assets<Mesh>>();
            let mut heights = Vec::new();
            for (_, mesh) in meshes.iter() {
                let Some(VertexAttributeValues::Float32x3(corners)) =
                    mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                else {
                    panic!("a terrain's mesh has positions");
                };
                heights.extend(corners.iter().map(|corner| corner[1]));
            }
            heights.sort_by(f32::total_cmp);
            heights.dedup();
            heights
        };
        assert_eq!(heights(&world), [0.0]);
        let (file, _) = terrain(Vec::new(), Vec::new());
        let step = world.resource::<GroundHeights>().grid().step();
        let samples = vec![1, 0, 0, 0, 0, 0];
        let grid = HeightGrid::new([Num::ZERO; 2], Num::int(10), step, 3, samples).unwrap();
        world.insert_resource(GroundHeights::of(grid, Some(file.quads())));
        world.run_system_once(TerrainViewPlugin::follow).unwrap();
        assert_eq!(heights(&world), [0.0, 0.625]);
        // Each drawn mesh lies under the light's one image, baked again in its place: level, a
        // sun of 1 straight down gives 255; the first sample's raise tilts it and its east and
        // south neighbors, the first's by 0.0625 on both axes, a share of 1 / √1.0078 = 0.9961,
        // 254.0 truncated to 254, the others' by 0.0625 over two cells or one, 254 too.
        let mut lightmaps = world.query::<&Lightmap>();
        let lit: Vec<_> = lightmaps.iter(&world).map(|map| map.image.id()).collect();
        assert_eq!(lit.len(), meshes);
        assert!(lit.iter().all(|&image| image == lit[0]));
        let images = world.resource::<Assets<Image>>();
        let texels = images.get(lit[0]).unwrap().data.as_ref().unwrap();
        let reds: Vec<u8> = texels.iter().step_by(4).copied().collect();
        assert_eq!(reds, [254, 254, 255, 254, 255, 255]);
    }
    // A map of no terrain, or of no heights, draws none.
    let mut bare = world_of(ClientLoad::default());
    TerrainViewPlugin::draw(&mut bare);
    assert!(drawn(&mut bare).is_empty());
    assert!(!bare.contains_resource::<MinimapGround>());
}

#[test]
fn a_water_surface_draws_its_triangles_in_its_color_over_the_ground_and_flows() {
    let surface = |color: [f32; 3], flow: Vec2| WaterSurface {
        texture: None,
        color,
        flow,
        vertices: [([0.0, 0.0], 0.0), ([10.0, 0.0], 0.5), ([10.0, -10.0], 1.0)]
            .map(|([x, z], opacity)| WaterVertex {
                position: Vec3::new(x, 7.0, z),
                uv: Vec2::new(x / 150.0, z / 150.0),
                opacity,
            })
            .to_vec(),
        triangles: vec![[0, 1, 2]],
    };
    let still = surface([0.5, 0.25, 1.0], Vec2::ZERO);
    let flowing = surface([1.0; 3], Vec2::new(0.5, -0.25));
    let (file, heights) = terrain(Vec::new(), vec![still, flowing]);
    let image = TerrainImage::of_texels(UVec2::splat(4), [9, 8, 7, 255].repeat(16));
    let mut world = world_of(ClientLoad {
        terrain: Some(file),
        terrain_image: Some(image),
        ..ClientLoad::default()
    });
    world.insert_resource(heights);
    TerrainViewPlugin::draw(&mut world);
    // The ground, then each surface: its color unlit, blended after the ground's marks, and its
    // vertices' opacities as their colors' alpha; the flowing one flows.
    let mut drawn = world.query::<(&Mesh3d, &MeshMaterial3d<FileMaterial>, Option<&WaterFlow>)>();
    let materials = world.resource::<Assets<FileMaterial>>();
    let meshes = world.resource::<Assets<Mesh>>();
    let mut water: Vec<_> = drawn
        .iter(&world)
        .filter_map(|(mesh, material, flow)| {
            let material = materials.get(&material.0).unwrap();
            material.base.unlit.then(|| {
                let mesh = meshes.get(&mesh.0).unwrap();
                let Some(VertexAttributeValues::Float32x4(colors)) =
                    mesh.attribute(Mesh::ATTRIBUTE_COLOR)
                else {
                    panic!("a water surface's mesh has colors");
                };
                let alphas: Vec<f32> = colors.iter().map(|color| color[3]).collect();
                let indices: Vec<usize> = mesh.indices().unwrap().iter().collect();
                assert_eq!(material.base.depth_bias, f32::MIN / 4.0);
                assert_eq!(material.extension.factors, Factors::Alpha);
                (material.base.base_color, alphas, indices, flow.copied())
            })
        })
        .collect();
    water.sort_by_key(|(.., flow)| flow.is_some());
    assert_eq!(
        water,
        [
            (
                Color::srgb(0.5, 0.25, 1.0),
                vec![0.0, 0.5, 1.0],
                vec![0, 1, 2],
                None
            ),
            (
                Color::srgb(1.0, 1.0, 1.0),
                vec![0.0, 0.5, 1.0],
                vec![0, 1, 2],
                Some(WaterFlow(Vec2::new(0.5, -0.25)))
            ),
        ]
    );
    // After 5 s, the flowing surface's texture has moved 2.5 repeats across, 0.5 within one,
    // and -1.25 along, 0.75 within one; the still one has not moved.
    let mut time = Time::<()>::default();
    time.advance_by(Duration::from_secs(5));
    world.insert_resource(time);
    world.run_system_once(TerrainViewPlugin::flow).unwrap();
    let mut moved: Vec<Vec2> = world
        .resource::<Assets<FileMaterial>>()
        .iter()
        .filter(|(_, material)| material.base.unlit)
        .map(|(_, material)| material.base.uv_transform.translation)
        .collect();
    moved.sort_by(|a, b| a.x.total_cmp(&b.x));
    assert_eq!(moved, [Vec2::ZERO, Vec2::new(0.5, 0.75)]);
    assert_eq!(
        WaterFlow(Vec2::new(0.5, -0.25)).offset(Duration::ZERO),
        Vec2::ZERO
    );
}
