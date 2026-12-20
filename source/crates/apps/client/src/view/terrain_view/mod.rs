use std::time::Duration;

use bevy::app::{App, Plugin, Startup, Update};
use bevy::asset::{AssetServer, Assets, Handle, RenderAssetUsages};
use bevy::color::Color;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::component::Component;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::resource_exists;
use bevy::ecs::system::{Query, Res, ResMut};
use bevy::ecs::world::{Mut, World};
use bevy::image::{Image, ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::math::{Affine2, Rect, Vec2};
use bevy::mesh::{Indices, Mesh, Mesh3d, PrimitiveTopology};
use bevy::pbr::{Lightmap, MeshMaterial3d, StandardMaterial};
use bevy::time::Time;
use campfire_client_files::{Minimap, TerrainFile, WaterSurface};
use campfire_units::HeightGrid;

use crate::view::client_data::ClientLoad;
use crate::view::file_material::{FileBlend, FileMaterial, FileMaterialPlugin};
use crate::view::ground_heights::GroundHeights;
use crate::view::match_hud::MatchHud;
use crate::view::minimap::terrain_raster::{TerrainRaster, TerrainSource};
use crate::view::package_source::PackageAssets;
use crate::view::scene_lights::EXPOSURE;
use crate::view::terrain_meshes::TerrainMeshes;

/// Draws a map's terrain, its file and its composed texture as the client data keeps them
/// (02-engine-core.md, Client): lays its ground, its overlays and its decals over the map's
/// heights, lit by the map's lights as every model is, and its water's surfaces over them, their
/// textures flowing. A map with no terrain draws none.
#[derive(Debug)]
pub(crate) struct TerrainViewPlugin;

/// The overlays' lift over the ground, so they draw over the quads they share a depth with.
const OVERLAY_BIAS: i32 = 1;

/// The terrain drawn: its file, the grid it was laid over, and the meshes of its ground and its
/// overlays, which it lays again over the ground a building lowers (04-capabilities/00-overview.md,
/// A building flattens the ground under it).
#[derive(Resource, Debug)]
struct DrawnTerrain {
    file: TerrainFile,
    grid: HeightGrid,
    ground: Handle<Mesh>,
    overlay: Option<Handle<Mesh>>,
    light: Handle<Image>,
}

/// A water surface's flow, in repeats of its texture a second, which moves its material's
/// texture each frame.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
struct WaterFlow(Vec2);

impl Plugin for TerrainViewPlugin {
    fn build(&self, app: &mut App) {
        FileMaterialPlugin::require(app);
        app.add_systems(Startup, Self::draw);
        let follow = Self::follow.run_if(resource_exists::<DrawnTerrain>);
        app.add_systems(Update, (follow.after(GroundHeights::follow), Self::flow));
    }
}

impl TerrainViewPlugin {
    /// Builds the meshes of the map's terrain, and spawns the ground and its overlays, each of
    /// the file's surface and of its texture, which it takes of the start's files.
    fn draw(world: &mut World) {
        world.resource_scope(|world, mut load: Mut<'_, ClientLoad>| {
            let load = &mut *load;
            let (Some(file), Some(heights)) =
                (&load.terrain, world.get_resource::<GroundHeights>())
            else {
                return;
            };
            let grid = heights.grid();
            let image = load
                .terrain_image
                .take()
                .expect("a terrain kept is read with its texture, and drawn once");
            // The minimap's terrain, of the HUD's look, as the composed texture shows it
            // (02-engine-core.md, The minimap is drawn from the terrain at load).
            let look = world
                .get_resource::<MatchHud>()
                .map_or_else(Minimap::default, |hud| hud.0.minimap.clone());
            let terrain = TerrainSource {
                image: &image,
                quads: file.quads(),
                grid,
            };
            let minimap = TerrainRaster::of(terrain, &look);
            let TerrainMeshes {
                ground,
                overlay,
                light,
            } = TerrainMeshes::of(file, grid);
            let laid = grid.clone();
            world.insert_resource(minimap);
            let texture = world
                .resource_mut::<Assets<Image>>()
                .add(image.into_image());
            let light = world
                .resource_mut::<Assets<Image>>()
                .add(light.into_image());
            let surface = file.surface();
            // The surface's reflectance is half its specular factor, as Bevy's glTF loader reads
            // `KHR_materials_specular`.
            let ground_material = StandardMaterial {
                base_color_texture: Some(texture),
                metallic: surface.metallic,
                perceptual_roughness: surface.roughness,
                reflectance: surface.specular * 0.5,
                lightmap_exposure: 1.0 / EXPOSURE.exposure(),
                ..StandardMaterial::default()
            };
            let overlay_material = FileBlend::ground(ground_material.clone(), OVERLAY_BIAS);
            let mut materials = world.resource_mut::<Assets<FileMaterial>>();
            let overlay_material = materials.add(overlay_material);
            let ground_material = materials.add(FileBlend::opaque(ground_material));
            let mut meshes = world.resource_mut::<Assets<Mesh>>();
            let ground = meshes.add(ground.into_mesh());
            let overlay = (!overlay.indices.is_empty()).then(|| meshes.add(overlay.into_mesh()));
            // Its baked light over the whole grid, a sample a texel (02-engine-core.md, The
            // terrain's light is baked at its samples).
            let lightmap = Lightmap {
                image: light.clone(),
                uv_rect: Rect::new(0.0, 0.0, 1.0, 1.0),
                bicubic_sampling: false,
            };
            world.spawn((
                Mesh3d(ground.clone()),
                MeshMaterial3d(ground_material),
                lightmap.clone(),
            ));
            if let Some(overlay) = &overlay {
                world.spawn((
                    Mesh3d(overlay.clone()),
                    MeshMaterial3d(overlay_material),
                    lightmap,
                ));
            }
            for surface in file.water() {
                Self::draw_water(world, surface);
            }
            world.insert_resource(DrawnTerrain {
                file: file.clone(),
                grid: laid,
                ground,
                overlay,
                light,
            });
        });
    }

    /// Spawns the mesh of the water surface `surface`, in its color, unlit, its texture repeated
    /// and loaded by the asset server, and its flow when it flows.
    fn draw_water(world: &mut World, surface: &WaterSurface) {
        let repeated = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
        let texture = (surface.texture.as_ref()).map(|path| {
            PackageAssets::mode_texture(world.resource::<AssetServer>(), path, repeated)
        });
        let [red, green, blue] = surface.color;
        let material = FileBlend::water(StandardMaterial {
            base_color: Color::srgb(red, green, blue),
            base_color_texture: texture,
            ..StandardMaterial::default()
        });
        let material = world.resource_mut::<Assets<FileMaterial>>().add(material);
        let mesh = Self::water_mesh(surface);
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        let mut water = world.spawn((Mesh3d(mesh), MeshMaterial3d(material)));
        if surface.flow != Vec2::ZERO {
            water.insert(WaterFlow(surface.flow));
        }
    }

    /// The mesh of `surface`: its vertices, facing up, each of its opacity as its color's alpha,
    /// and its triangles, in the render world alone.
    fn water_mesh(surface: &WaterSurface) -> Mesh {
        let vertices = &surface.vertices;
        let positions: Vec<[f32; 3]> = vertices.iter().map(|at| at.position.to_array()).collect();
        let uvs: Vec<[f32; 2]> = vertices.iter().map(|at| at.uv.to_array()).collect();
        let colors: Vec<[f32; 4]> = (vertices.iter())
            .map(|at| [1.0, 1.0, 1.0, at.opacity])
            .collect();
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_NORMAL,
            vec![[0.0, 1.0, 0.0]; vertices.len()],
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(surface.triangles.as_flattened().to_vec()))
    }

    /// Moves each flowing water surface's texture by its flow over the time since the start,
    /// within one repeat, so its offset keeps its precision however long the match runs.
    fn flow(
        time: Res<'_, Time>,
        waters: Query<'_, '_, (&WaterFlow, &MeshMaterial3d<FileMaterial>)>,
        mut materials: ResMut<'_, Assets<FileMaterial>>,
    ) {
        for (flow, material) in &waters {
            let mut material = (materials.get_mut(&material.0))
                .expect("a water surface's material is of its own assets");
            material.base.uv_transform = Affine2::from_translation(flow.offset(time.elapsed()));
        }
    }

    /// Lays the terrain's meshes again over the ground's heights where they changed from those
    /// it was laid over, as a building lowers them, once it is drawn, over the ground's heights.
    /// The minimap keeps the ground it drew at load.
    fn follow(
        heights: Res<'_, GroundHeights>,
        mut drawn: ResMut<'_, DrawnTerrain>,
        mut meshes: ResMut<'_, Assets<Mesh>>,
        mut images: ResMut<'_, Assets<Image>>,
    ) {
        if !heights.is_changed() || drawn.grid == *heights.grid() {
            return;
        }
        let drawn = &mut *drawn;
        drawn.grid.clone_from(heights.grid());
        let TerrainMeshes {
            ground,
            overlay,
            light,
        } = TerrainMeshes::of(&drawn.file, &drawn.grid);
        // Of one size and format, the image keeps its texture, which the lightmap holds.
        images
            .insert(&drawn.light, light.into_image())
            .expect("the terrain's light is of its own assets");
        meshes
            .insert(&drawn.ground, ground.into_mesh())
            .expect("the terrain's mesh is of its own assets");
        if let Some(handle) = &drawn.overlay {
            meshes
                .insert(handle, overlay.into_mesh())
                .expect("the terrain's mesh is of its own assets");
        }
    }
}

impl WaterFlow {
    /// Its texture's offset after `elapsed`, within one repeat.
    fn offset(self, elapsed: Duration) -> Vec2 {
        let seconds = elapsed.as_secs_f64();
        let within = |flow: f32| (f64::from(flow) * seconds).rem_euclid(1.0) as f32;
        Vec2::new(within(self.0.x), within(self.0.y))
    }
}

#[cfg(test)]
mod tests;
