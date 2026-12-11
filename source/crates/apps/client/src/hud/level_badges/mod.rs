use bevy::asset::{AssetPath, AssetServer, Assets, Handle};
use bevy::camera::visibility::Visibility;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::entity::Entity;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::{Added, Allow, Changed, Has, Or, With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::image::Image;
use bevy::material::AlphaMode;
use bevy::math::{Affine2, Rect, Vec2};
use bevy::pbr::{MeshMaterial3d, StandardMaterial};
use campfire_sim::Unpredicted;
use campfire_stats::Level;
use campfire_units::Dead;
use campfire_values::PackageIndex;

use crate::hud::gauge::Gauge;
use crate::hud::gauged::{LevelBadge, NewlyGauged, Roots};
use crate::view::drawing::{Drawing, DrawingOf};
use crate::view::match_hud::MatchHud;
use crate::view::package_source::PackageAssets;

/// The material of each level's icon from 2, of the HUD file's rectangles of its textures, each
/// fitted to its rectangle once its texture loads.
#[derive(Resource, Debug, Default)]
pub(super) struct LevelBadges(Vec<BadgeMaterial>);

/// A level's material: its texture, the rectangle of it the icon shows, in pixels, and whether
/// its texture's coordinates fit the rectangle yet.
#[derive(Debug)]
struct BadgeMaterial {
    image: Handle<Image>,
    rect: Rect,
    material: Handle<StandardMaterial>,
    fitted: bool,
}

/// The drawn units whose level changed.
type ChangedLevels<'w, 's> = Query<
    'w,
    's,
    Entity,
    (
        With<Drawing>,
        Or<(Changed<Level>, Added<Dead>)>,
        Allow<Unpredicted>,
    ),
>;

/// What a badge shows of each unit: its drawing, its level and whether it is dead.
type Leveled<'w, 's> =
    Query<'w, 's, (&'static Drawing, Option<&'static Level>, Has<Dead>), Allow<Unpredicted>>;

/// The badges, by their units' gauges.
type Badges<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut MeshMaterial3d<StandardMaterial>,
        &'static mut Visibility,
    ),
    (With<LevelBadge>, Without<Gauge>),
>;

/// The texture coordinates of a badge's quad that show `rect` of its texture of `size`, its
/// pixels as shares of the texture's.
fn badge_uv(rect: Rect, size: Vec2) -> Affine2 {
    Affine2::from_scale_angle_translation(rect.size() / size, 0.0, rect.min / size)
}

impl LevelBadges {
    /// Makes the material of each level's icon of the match's HUD file, its texture of the mode's
    /// package.
    pub(super) fn load(
        hud: Res<'_, MatchHud>,
        assets: Res<'_, AssetServer>,
        mut materials: ResMut<'_, Assets<StandardMaterial>>,
        mut commands: Commands<'_, '_>,
    ) {
        let badges = hud.0.level_icons.iter().map(|icon| {
            let path = PackageAssets::asset_path(PackageIndex::MODE, &icon.texture);
            let image: Handle<Image> = assets.load(AssetPath::from(path));
            let [left, top, right, bottom] = icon.rect.edges().map(f32::from);
            BadgeMaterial {
                material: materials.add(StandardMaterial {
                    base_color_texture: Some(image.clone()),
                    unlit: true,
                    alpha_mode: AlphaMode::Blend,
                    ..StandardMaterial::default()
                }),
                image,
                rect: Rect::new(left, top, right, bottom),
                fitted: false,
            }
        });
        commands.insert_resource(Self(badges.collect()));
    }

    /// Fits each level's material to its icon's rectangle once its texture loads, as a
    /// rectangle's share of its texture's size.
    pub(super) fn fit(
        mut badges: ResMut<'_, Self>,
        images: Res<'_, Assets<Image>>,
        mut materials: ResMut<'_, Assets<StandardMaterial>>,
    ) {
        for badge in badges.0.iter_mut().filter(|badge| !badge.fitted) {
            let Some(image) = images.get(&badge.image) else {
                continue;
            };
            let size = image.size_f32();
            if let Some(mut material) = materials.get_mut(&badge.material) {
                material.uv_transform = badge_uv(badge.rect, size);
            }
            badge.fitted = true;
        }
    }

    /// Shows the badge of each drawn unit whose level changed, that died or came back, or whose
    /// gauges are new: the icon of its level, none at level 1 or past the HUD file's last icon,
    /// nor while it is dead.
    pub(super) fn show(
        badges: Res<'_, Self>,
        (changed, newly, gauged): (ChangedLevels<'_, '_>, NewlyGauged<'_, '_>, Roots<'_, '_>),
        mut revived: RemovedComponents<'_, '_, Dead>,
        units: Leveled<'_, '_>,
        mut shown: Badges<'_, '_>,
    ) {
        let new = newly.iter().map(|&DrawingOf(unit)| unit);
        for unit in changed.iter().chain(new).chain(revived.read()) {
            let Ok((drawing, level, dead)) = units.get(unit) else {
                continue;
            };
            let badge = gauged
                .get(drawing.root())
                .ok()
                .and_then(|gauged| gauged.stand)
                .and_then(|parts| parts.badge);
            let Some(Ok((mut material, mut visibility))) = badge.map(|badge| shown.get_mut(badge))
            else {
                continue;
            };
            let at = level.map_or(1, |level| level.get());
            let icon = usize::try_from(at)
                .ok()
                .and_then(|at| at.checked_sub(2))
                .and_then(|at| badges.0.get(at))
                .filter(|_| !dead);
            match icon {
                Some(icon) => {
                    if material.0 != icon.material {
                        material.0 = icon.material.clone();
                    }
                    visibility.set_if_neq(Visibility::Inherited);
                }
                None => {
                    visibility.set_if_neq(Visibility::Hidden);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
