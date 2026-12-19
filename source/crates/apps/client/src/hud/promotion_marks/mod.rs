use std::num::NonZeroU64;
use std::time::Duration;

use bevy::asset::{AssetPath, AssetServer, Assets, Handle};
use bevy::camera::visibility::Visibility;
use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::message::MessageReader;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::image::Image;
use bevy::material::AlphaMode;
use bevy::math::{Affine2, Rect, Vec3};
use bevy::mesh::Mesh3d;
use bevy::pbr::{MeshMaterial3d, StandardMaterial};
use bevy::time::Time;
use bevy::transform::components::Transform;
use campfire_client_files::PromotionMark;
use campfire_values::PackageIndex;

use crate::hud::HudPalette;
use crate::hud::gauged::GaugeStand;
use crate::view::float_num::FloatNum;
use crate::view::level_rise::LevelRise;
use crate::view::match_hud::MatchHud;
use crate::view::package_source::PackageAssets;
use crate::view::scene_view::MARKS;

/// The mark a unit's rise shows over it, of the HUD file, and the marks shown, the oldest first
/// (02-engine-core.md, A level's rise shows over its unit): each a root that rises from where its
/// unit stood, a stand on it that faces the camera at a pixel a unit, as a unit's bars do
/// (02-engine-core.md, Bars in screen space), and a quad on the stand of its own material, whose
/// frame and alpha change as it shows. At most `MOST_SHOWN` show, a new one past them taking the
/// oldest's place.
#[derive(Resource, Debug)]
pub(super) struct PromotionMarks {
    look: MarkLook,
    shown: Vec<ShownMark>,
}

/// How a mark shows: its icon's frames, each shown `frame_ms`, in a loop; how long it shows and
/// fades at its end; how far it rises a second; and the pixels of the screen a pixel of a frame
/// spans.
#[derive(Debug)]
struct MarkLook {
    frames: Vec<MarkFrame>,
    frame_ms: u64,
    show: Duration,
    fade: Duration,
    rise: f32,
    scale: f32,
}

/// A frame of the mark's icon: its texture, and the rectangle of it the frame shows, in pixels.
#[derive(Debug)]
struct MarkFrame {
    image: Handle<Image>,
    rect: Rect,
}

/// A mark shown: its root, its quad and the quad's material, when it started, where its unit
/// stood, and the frame its material shows once its texture loads, none before.
#[derive(Debug)]
struct ShownMark {
    root: Entity,
    quad: Entity,
    material: Handle<StandardMaterial>,
    start: Duration,
    at: Vec3,
    drawn: Option<usize>,
}

/// Where a mark stands in its life: the frame it shows, its alpha, and how far it rose.
#[derive(Debug, Clone, Copy, PartialEq)]
struct MarkPose {
    frame: usize,
    alpha: f32,
    lift: f32,
}

impl PromotionMarks {
    /// The most marks shown at once: a rise past them takes the oldest's place.
    const MOST_SHOWN: usize = 64;

    /// The marks of `mark`, none shown, each frame's texture of the mode's package.
    fn of(mark: &PromotionMark, assets: &AssetServer) -> Self {
        let icon = mark.icon();
        let frames = icon.frames().iter().map(|frame| {
            let path = PackageAssets::asset_path(PackageIndex::MODE, &frame.texture);
            let [left, top, right, bottom] = frame.rect.edges().map(f32::from);
            MarkFrame {
                image: assets.load(AssetPath::from(path)),
                rect: Rect::new(left, top, right, bottom),
            }
        });
        Self {
            look: MarkLook {
                frames: frames.collect(),
                frame_ms: u64::from(icon.frame_ms()).max(1),
                show: Duration::from_millis(NonZeroU64::from(mark.show_ms()).get()),
                fade: Duration::from_millis(u64::from(mark.fade_ms())),
                rise: mark.rise().float(),
                scale: mark.scale().float(),
            },
            shown: Vec::new(),
        }
    }

    /// Loads the HUD file's mark, of a mode that gives one, as the HUD file comes.
    pub(super) fn load(
        hud: Res<'_, MatchHud>,
        assets: Res<'_, AssetServer>,
        mut commands: Commands<'_, '_>,
    ) {
        if let Some(mark) = &hud.0.promotion {
            commands.insert_resource(Self::of(mark, &assets));
        }
    }

    /// Shows a mark over each unit whose level rose, from where it stood, past `MOST_SHOWN` in
    /// the oldest's place; then rises each, shows its frame and its alpha, and takes each whose
    /// show ended away.
    pub(super) fn show(
        mut marks: ResMut<'_, Self>,
        (palette, time): (Res<'_, HudPalette>, Res<'_, Time>),
        (images, mut materials): (Res<'_, Assets<Image>>, ResMut<'_, Assets<StandardMaterial>>),
        mut rises: MessageReader<'_, '_, LevelRise>,
        mut roots: Query<'_, '_, &mut Transform>,
        mut commands: Commands<'_, '_>,
    ) {
        let now = time.elapsed();
        let marks = &mut *marks;
        for rise in rises.read() {
            if marks.shown.len() == Self::MOST_SHOWN {
                commands.entity(marks.shown.remove(0).root).despawn();
            }
            let material = materials.add(StandardMaterial {
                base_color: Color::NONE,
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                ..StandardMaterial::default()
            });
            let root = (Transform::from_translation(rise.at), Visibility::default());
            let root = commands.spawn(root).id();
            let stand = (GaugeStand, Transform::default(), ChildOf(root));
            let stand = commands.spawn(stand).id();
            let quad = (
                Mesh3d(palette.quad.clone()),
                MARKS,
                MeshMaterial3d(material.clone()),
                Transform::from_scale(Vec3::ZERO),
                ChildOf(stand),
            );
            let quad = commands.spawn(quad).id();
            marks.shown.push(ShownMark {
                root,
                quad,
                material,
                start: now,
                at: rise.at,
                drawn: None,
            });
        }
        let Self { look, shown } = marks;
        shown.retain_mut(|mark| {
            let age = now.saturating_sub(mark.start);
            if age >= look.show {
                commands.entity(mark.root).despawn();
                return false;
            }
            let pose = look.pose(age);
            if let Ok(mut place) = roots.get_mut(mark.root) {
                place.translation = mark.at + Vec3::Y * pose.lift;
            }
            let frame = &look.frames[pose.frame];
            // A quad spawned this frame stands from the next.
            let (Some(image), Ok(mut quad)) = (images.get(&frame.image), roots.get_mut(mark.quad))
            else {
                return true;
            };
            let fresh = mark.drawn != Some(pose.frame);
            let faded = materials
                .get(&mark.material)
                .is_some_and(|material| material.base_color.alpha() != pose.alpha);
            if fresh {
                let size = frame.rect.size() * look.scale;
                quad.scale = Vec3::new(size.x, 1.0, size.y);
                mark.drawn = Some(pose.frame);
            }
            if (fresh || faded)
                && let Some(mut material) = materials.get_mut(&mark.material)
            {
                if fresh {
                    let texture = image.size_f32();
                    material.base_color_texture = Some(frame.image.clone());
                    material.uv_transform = Affine2::from_scale_angle_translation(
                        frame.rect.size() / texture,
                        0.0,
                        frame.rect.min / texture,
                    );
                }
                material.base_color = Color::WHITE.with_alpha(pose.alpha);
            }
            true
        });
    }
}

impl MarkLook {
    /// The pose of a mark `age` into its show: the frame of its loop, its alpha, falling
    /// linearly to none over its fade's end, as `updateAndDrawWorldAnimations` sets a world
    /// animation's alpha to its frames left over its fade's, and how far it rose.
    fn pose(&self, age: Duration) -> MarkPose {
        let left = self.show.saturating_sub(age);
        let alpha = if left < self.fade {
            left.as_secs_f32() / self.fade.as_secs_f32()
        } else {
            1.0
        };
        let frames = u64::try_from(self.frames.len()).expect("a count fits u64");
        let frame = (age.as_millis() / u128::from(self.frame_ms)) % u128::from(frames);
        MarkPose {
            frame: usize::try_from(frame).expect("a frame below the count fits usize"),
            alpha,
            lift: self.rise * age.as_secs_f32(),
        }
    }
}

#[cfg(test)]
mod tests;
