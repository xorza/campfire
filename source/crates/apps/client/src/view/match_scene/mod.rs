use bevy::asset::Assets;
use bevy::camera::ClearColor;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::lifecycle::Add;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Allow, With};
use bevy::ecs::system::{Commands, Query, Res, ResMut, Single};
use bevy::light::DirectionalLight;
use bevy::math::Vec3;
use bevy::mesh::{Mesh, Mesh3d, Meshable};
use bevy::pbr::{MeshMaterial3d, StandardMaterial};
use bevy::shape::{Plane3d, Sphere};
use bevy::transform::components::Transform;
use bevy::window::Window;
use campfire_host::JoinState;
use campfire_mode::MatchEnd;
use campfire_sim::Unpredicted;
use campfire_units::MapBook;

use crate::engine_text::{EngineMessage, EngineText};
use crate::own_result::OwnResult;
use crate::view::camera_rig::CameraRig;
use crate::view::client_data::ClientLoad;
use crate::view::float_num::FloatNum;
use crate::view::match_colors::MatchColors;
use crate::view::palette::Palette;
use crate::view::scene_lights::{SceneLights, Sun};
use crate::view::shot_dress::SHOT_RADIUS;

/// The match's scene, and its end on it: the background, the map's lights, the view's own ground
/// where no terrain draws it, and the palette, set as the client starts; and the match's result,
/// shown on that ground and in the window's title as it arrives.
#[derive(Debug)]
pub(crate) struct MatchScene;

/// The ground the match is drawn on, which shows the match's result once it ends.
#[derive(Component, Debug)]
pub(super) struct SceneGround;

impl MatchScene {
    /// Sets the background, the camera file's, the map's lights or one plain sun, the view's own ground over the
    /// map's bounds unless the map has a terrain, and the palette.
    pub(super) fn set(
        (load, colors, map): (Res<'_, ClientLoad>, Res<'_, MatchColors>, Res<'_, MapBook>),
        mut commands: Commands<'_, '_>,
        mut meshes: ResMut<'_, Assets<Mesh>>,
        mut materials: ResMut<'_, Assets<StandardMaterial>>,
    ) {
        let [r, g, b] = load.camera.unwrap_or(CameraRig::DEFAULT).background;
        commands.insert_resource(ClearColor(Color::srgb_u8(r, g, b)));
        match &load.lights {
            Some(lights) => {
                let SceneLights { ambient, suns } = SceneLights::of(lights);
                commands.insert_resource(ambient);
                for Sun { light, transform } in suns {
                    commands.spawn((light, transform));
                }
            }
            None => {
                commands.spawn((
                    DirectionalLight::default(),
                    Transform::from_xyz(4.0, 10.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
                ));
            }
        }
        if load.terrain.is_none() {
            let [min, max] = [map.bounds.min(), map.bounds.max()].map(|at| at.map(FloatNum::float));
            let center = Vec3::new(
                f32::midpoint(min[0], max[0]),
                0.0,
                f32::midpoint(min[1], max[1]),
            );
            let plane = Plane3d::default()
                .mesh()
                .size(max[0] - min[0], max[1] - min[1]);
            commands.spawn((
                SceneGround,
                Mesh3d(meshes.add(plane)),
                MeshMaterial3d(materials.add(Color::srgb(0.3, 0.33, 0.28))),
                Transform::from_translation(center),
            ));
        }
        let palette = Palette {
            projectile: meshes.add(Sphere::new(SHOT_RADIUS).mesh()),
            own: materials.add(Color::srgb(1.0, 0.85, 0.2)),
            worn: (colors.worn())
                .map(|[r, g, b]| materials.add(Color::srgb_u8(r, g, b)))
                .collect(),
            dead: materials.add(Color::srgb(0.22, 0.22, 0.24)),
            shot: materials.add(Color::srgb(1.0, 0.95, 0.6)),
        };
        commands.insert_resource(palette);
    }

    /// Gives the palette's figures the match's colors as they change.
    pub(super) fn recolor(
        colors: Res<'_, MatchColors>,
        palette: Res<'_, Palette>,
        mut materials: ResMut<'_, Assets<StandardMaterial>>,
    ) {
        for (worn, [r, g, b]) in palette.worn.iter().zip(colors.worn()) {
            let mut material = materials.get_mut(worn).expect("the palette's own material");
            material.base_color = Color::srgb_u8(r, g, b);
        }
    }

    /// Shows the match's end for the client's team, as it reaches the match's entity: the window's
    /// title names it in the engine's text, and the view's own ground turns gold for a victory,
    /// dark red for a defeat and gray for a draw.
    pub(super) fn show_end(
        added: On<'_, '_, Add<MatchEnd>>,
        (ends, state, text): (
            Query<'_, '_, &MatchEnd, Allow<Unpredicted>>,
            Res<'_, JoinState>,
            Res<'_, EngineText>,
        ),
        ground: Option<Single<'_, '_, &mut MeshMaterial3d<StandardMaterial>, With<SceneGround>>>,
        mut windows: Query<'_, '_, &mut Window>,
        mut materials: ResMut<'_, Assets<StandardMaterial>>,
    ) {
        let end = ends.get(added.entity).expect("the match's end it reached");
        let own = OwnResult::of(end.result(), state.team());
        let (title, color) = match own {
            Some(OwnResult::Victory) => (EngineMessage::Victory, Color::srgb(0.75, 0.6, 0.15)),
            Some(OwnResult::Defeat) => (EngineMessage::Defeat, Color::srgb(0.4, 0.08, 0.06)),
            Some(OwnResult::Draw) | None => {
                (EngineMessage::MatchEnded, Color::srgb(0.35, 0.35, 0.35))
            }
        };
        let title = text.text(title);
        if let Some(ground) = ground {
            ground.into_inner().0 = materials.add(color);
        }
        for mut window in &mut windows {
            window.title.clone_from(&title);
        }
    }
}

#[cfg(test)]
mod tests;
