use bevy::math::{UVec2, Vec2};
use campfire_client_files::{
    GroundQuad, Overlay, TerrainDecals, TerrainFile, TerrainFileFields, TerrainQuads,
    TerrainSurface, TerrainTexture,
};
use campfire_math::Num;
use campfire_units::HeightGrid;

use super::*;
use crate::view::client_data::terrain_image::TerrainImage;

/// A terrain of the two cells of 3 × 2 samples 10 m apart, of a texture of 4 × 4 texels, with
/// `overlays`; and its heights.
fn terrain(overlays: Vec<Overlay>) -> (TerrainFile, GroundHeights) {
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
        let (file, heights) = terrain(overlays);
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
        // The one texture, the start's, taken from its files; and the minimap's ground of it.
        let images = world.resource::<Assets<Image>>();
        let sizes: Vec<_> = images.iter().map(|(_, image)| image.size()).collect();
        assert_eq!(sizes, [UVec2::splat(4)]);
        assert!(world.resource::<ClientLoad>().terrain_image.is_none());
        assert!(world.contains_resource::<MinimapGround>());
    }
    // A map of no terrain, or of no heights, draws none.
    let mut bare = world_of(ClientLoad::default());
    TerrainViewPlugin::draw(&mut bare);
    assert!(drawn(&mut bare).is_empty());
    assert!(!bare.contains_resource::<MinimapGround>());
}
