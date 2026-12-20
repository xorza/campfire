use bevy::app::{App, Plugin, PostUpdate, Startup};
use bevy::asset::{AssetServer, Assets, Handle};
use bevy::camera::{Camera3d, Projection};
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::resource_exists;
use bevy::ecs::system::{Commands, Res, ResMut, Single};
use bevy::image::ImageSampler;
use bevy::math::Vec3;
use bevy::mesh::Mesh;
use bevy::time::Time;
use bevy::transform::components::Transform;
use bevy::window::{PrimaryWindow, Window};
use campfire_client_files::{Blend, MapWeather};

use crate::view::client_data::ClientLoad;
use crate::view::effects::group_mesh::{GroupKind, GroupMesh};
use crate::view::effects::particle_quads::{GroupQuads, ViewAxes};
use crate::view::file_material::{FileBlend, FileMaterial, FileMaterialPlugin};
use crate::view::float_num::FloatNum;
use crate::view::package_source::PackageAssets;
use crate::view::pixel_scale::PixelScale;
use crate::view::scene_view::MatchStages;
use crate::view::view_clock::ViewClock;
use crate::view::view_dice::ViewDice;

/// Draws a map's weather (02-engine-core.md, Weather falls about the camera).
#[derive(Debug)]
pub(crate) struct WeatherFallPlugin;

/// A map's weather as the client draws it: its numbers, the height each column of a tile of
/// `TILE` × `TILE` starts its fall at, the tile repeated over the lattice, its draw group's mesh
/// and its frame's quads.
#[derive(Resource, Debug)]
pub(crate) struct WeatherFall {
    fall: Fall,
    starts: Vec<f32>,
    mesh: GroupMesh,
    quads: GroupQuads,
}

/// A weather's numbers, in meters, seconds and pixels, and its columns each way of the box's
/// middle.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fall {
    side_m: f32,
    spacing_m: f32,
    speed_m_per_s: f32,
    sway_m: f32,
    sway_per_m: [f32; 2],
    size: f32,
    size_px: [f32; 2],
    half_columns: i32,
}

/// What a frame's flakes are laid for: the eye, how many meters a pixel spans before it, the
/// view's height in pixels, and the seconds since the match's start.
#[derive(Debug, Clone, Copy)]
struct FallView {
    eye: Transform,
    pixels: PixelScale,
    height_px: f32,
    elapsed_s: f64,
}

/// The side of the tile of the columns' starting heights (`SNOW_NOISE_X` and `SNOW_NOISE_Y`).
const TILE: usize = 64;
const SEED: u64 = 0x5_0A11;

impl Plugin for WeatherFallPlugin {
    fn build(&self, app: &mut App) {
        FileMaterialPlugin::require(app);
        app.add_systems(Startup, WeatherFall::load);
        app.add_systems(
            PostUpdate,
            WeatherFall::draw.run_if(resource_exists::<WeatherFall>),
        );
    }
}

impl WeatherFall {
    /// Loads the map's weather, as the start reads the client files; none of a map of none.
    fn load(
        load: Res<'_, ClientLoad>,
        assets: Res<'_, AssetServer>,
        mut materials: ResMut<'_, Assets<FileMaterial>>,
        mut commands: Commands<'_, '_>,
    ) {
        let Some(weather) = &load.weather else {
            return;
        };
        let texture =
            PackageAssets::mode_texture(&assets, weather.texture(), ImageSampler::Default);
        let material = materials.add(FileBlend::particles(texture, Blend::Alpha));
        commands.insert_resource(Self::of(weather, material));
    }

    /// The weather `weather` draws as, in `material`: each column of the tile starts at a height
    /// within its box, uniformly, as the view's dice draw it.
    fn of(weather: &MapWeather, material: Handle<FileMaterial>) -> Self {
        let side_m = weather.side_m().float();
        let spacing_m = weather.spacing_m().float();
        let half_columns = (side_m / spacing_m * 0.5).floor() as i32;
        let fall = Fall {
            side_m,
            spacing_m,
            speed_m_per_s: weather.speed_m_per_s().float(),
            sway_m: weather.sway_m().float(),
            sway_per_m: weather.sway_per_m().map(FloatNum::float),
            size: weather.size().float(),
            size_px: weather.size_px().map(FloatNum::float),
            half_columns: half_columns.min(i32::from(MapWeather::HALF_COLUMNS)),
        };
        let mut dice = ViewDice::new(SEED);
        Self {
            fall,
            starts: (0..TILE * TILE)
                .map(|_| dice.between(0.0, side_m))
                .collect(),
            mesh: GroupMesh::new(material, GroupKind::Particles),
            quads: GroupQuads::default(),
        }
    }

    /// Lays the frame's flakes about the camera and shows them, none while the match's stage
    /// hides the weather.
    fn draw(
        time: Res<'_, Time<ViewClock>>,
        stages: MatchStages<'_, '_>,
        camera: Single<'_, '_, (&Transform, &Projection), With<Camera3d>>,
        window: Single<'_, '_, &Window, With<PrimaryWindow>>,
        mut fall: ResMut<'_, Self>,
        mut meshes: ResMut<'_, Assets<Mesh>>,
        mut commands: Commands<'_, '_>,
    ) {
        let (eye, projection) = *camera;
        let view = FallView {
            eye: *eye,
            pixels: PixelScale::of(*eye, projection, window.height()),
            height_px: window.height(),
            elapsed_s: time.elapsed_secs_f64(),
        };
        let fall = &mut *fall;
        if stages.single().is_ok_and(|stage| stage.weather_hidden) {
            fall.quads.clear();
        } else {
            fall.lay(view);
        }
        fall.mesh.show(&mut fall.quads, &mut meshes, &mut commands);
    }

    /// Writes its quads of the flakes of the box about `view`'s eye, as `W3DSnowManager::render`
    /// lays its point sprites: a column at each whole count of spacings along the ground's `x`
    /// and `z`, as many on each side of the eye's; its flake fallen by the time's share of the
    /// fall through the box and the eye's height's share of a side, from the box's top a side
    /// over its bottom, half a side over the eye, past its column's start; swayed along each axis
    /// by its sway times the sine of its height times its rate, past its column's count; facing
    /// the eye, its pixels the view's height times its size over its distance from the eye, held
    /// within its least and most. A flake on the eye's plane or behind it is not drawn.
    fn lay(&mut self, view: FallView) {
        self.quads.clear();
        let Fall {
            side_m,
            spacing_m,
            speed_m_per_s,
            sway_m,
            sway_per_m: [rate_x, rate_z],
            size,
            size_px: [least, most],
            half_columns,
        } = self.fall;
        let eye = view.eye.translation;
        let period_s = f64::from(side_m / speed_m_per_s);
        let fallen = (view.elapsed_s % period_s) as f32 * speed_m_per_s + eye.y % side_m;
        let top = eye.y + side_m * 0.5;
        let middle = [eye.x, eye.z].map(|along| (along / spacing_m).floor() as i32);
        let axes = ViewAxes {
            right: view.eye.right().into(),
            up: view.eye.up().into(),
        };
        for row in middle[1] - half_columns..middle[1] + half_columns {
            for column in middle[0] - half_columns..middle[0] + half_columns {
                let tile = Self::tile_at(column) + Self::tile_at(row) * TILE;
                let height = top - (fallen + self.starts[tile]) % side_m;
                let [column, row] = [column, row].map(|count| count as f32);
                let point = Vec3::new(
                    column * spacing_m + sway_m * (height * rate_x + column).sin(),
                    height,
                    row * spacing_m + sway_m * (height * rate_z + row).sin(),
                );
                let Some(meters) = view.pixels.meters_at(point) else {
                    continue;
                };
                let pixels = (view.height_px * size / point.distance(eye)).clamp(least, most);
                let span = ViewAxes {
                    right: axes.right * (pixels * meters),
                    up: axes.up * (pixels * meters),
                };
                self.quads.square(point, span, [1.0; 4]);
            }
        }
    }

    /// The place along the tile of the column of count `count`.
    fn tile_at(count: i32) -> usize {
        usize::try_from(count.rem_euclid(TILE as i32))
            .expect("a remainder of a tile is no less than 0")
    }
}

#[cfg(test)]
mod tests;
