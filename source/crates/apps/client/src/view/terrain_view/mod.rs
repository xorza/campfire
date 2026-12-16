use bevy::app::{App, Plugin, Startup, Update};
use bevy::asset::{Assets, Handle};
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::resource_exists;
use bevy::ecs::system::{Res, ResMut};
use bevy::ecs::world::{Mut, World};
use bevy::image::Image;
use bevy::mesh::{Mesh, Mesh3d};
use bevy::pbr::{MeshMaterial3d, StandardMaterial};
use campfire_client_files::{Minimap, TerrainFile};
use campfire_units::HeightGrid;

use crate::view::client_data::ClientLoad;
use crate::view::file_material::{FileBlend, FileMaterial, FileMaterialPlugin};
use crate::view::ground_heights::GroundHeights;
use crate::view::match_hud::MatchHud;
use crate::view::minimap::{MinimapGround, TerrainSource};
use crate::view::terrain_meshes::TerrainMeshes;

/// Draws a map's terrain, its file and its composed texture as the client data keeps them
/// (02-engine-core.md, Client): lays its ground, its overlays and its decals over the map's
/// heights, lit by the map's lights as every model is. A map with no terrain draws none.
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
}

impl Plugin for TerrainViewPlugin {
    fn build(&self, app: &mut App) {
        FileMaterialPlugin::require(app);
        app.add_systems(Startup, Self::draw);
        let follow = Self::follow.run_if(resource_exists::<DrawnTerrain>);
        app.add_systems(Update, follow.after(GroundHeights::follow));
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
            let minimap = MinimapGround::of(terrain, &look);
            let TerrainMeshes { ground, overlay } = TerrainMeshes::of(file, grid);
            let laid = grid.clone();
            world.insert_resource(minimap);
            let texture = world
                .resource_mut::<Assets<Image>>()
                .add(image.into_image());
            let surface = file.surface();
            // The surface's reflectance is half its specular factor, as Bevy's glTF loader reads
            // `KHR_materials_specular`.
            let ground_material = StandardMaterial {
                base_color_texture: Some(texture),
                metallic: surface.metallic,
                perceptual_roughness: surface.roughness,
                reflectance: surface.specular * 0.5,
                ..StandardMaterial::default()
            };
            let overlay_material = FileBlend::ground(ground_material.clone(), OVERLAY_BIAS);
            let mut materials = world.resource_mut::<Assets<FileMaterial>>();
            let overlay_material = materials.add(overlay_material);
            let ground_material = materials.add(FileBlend::opaque(ground_material));
            let mut meshes = world.resource_mut::<Assets<Mesh>>();
            let ground = meshes.add(ground.into_mesh());
            let overlay = (!overlay.indices.is_empty()).then(|| meshes.add(overlay.into_mesh()));
            world.spawn((Mesh3d(ground.clone()), MeshMaterial3d(ground_material)));
            if let Some(overlay) = &overlay {
                world.spawn((Mesh3d(overlay.clone()), MeshMaterial3d(overlay_material)));
            }
            world.insert_resource(DrawnTerrain {
                file: file.clone(),
                grid: laid,
                ground,
                overlay,
            });
        });
    }

    /// Lays the terrain's meshes again over the ground's heights where they changed from those
    /// it was laid over, as a building lowers them, once it is drawn, over the ground's heights.
    /// The minimap keeps the ground it drew at load.
    fn follow(
        heights: Res<'_, GroundHeights>,
        mut drawn: ResMut<'_, DrawnTerrain>,
        mut meshes: ResMut<'_, Assets<Mesh>>,
    ) {
        if !heights.is_changed() || drawn.grid == *heights.grid() {
            return;
        }
        let drawn = &mut *drawn;
        drawn.grid.clone_from(heights.grid());
        let TerrainMeshes { ground, overlay } = TerrainMeshes::of(&drawn.file, &drawn.grid);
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

#[cfg(test)]
mod tests;
