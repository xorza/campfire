use bevy::asset::{AssetPath, AssetServer, Assets, Handle};
use bevy::camera::visibility::Visibility;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::entity::Entity;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::{Added, Allow, Changed, Has, Or, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy::ecs::world::Mut;
use bevy::image::Image;
use bevy::material::AlphaMode;
use bevy::math::{Affine2, Rect, Vec2};
use bevy::pbr::{MeshMaterial3d, StandardMaterial};
use bevy::transform::components::Transform;
use campfire_client_files::PanelIcon;
use campfire_common::Tick;
use campfire_names::MatchNames;
use campfire_sim::{MatchRate, SimTick, Unpredicted};
use campfire_units::Dead;
use campfire_values::{PackageIndex, Tag, TagSet, UnitTags};

use crate::hud::gauge::Layout;
use crate::hud::gauged::{NewlyGauged, Roots, TagIconQuad};
use crate::view::drawing::{Drawing, DrawingOf};
use crate::view::match_hud::MatchHud;
use crate::view::package_source::PackageAssets;

/// The icons the HUD file's tag marks show over their units' bars, each of a mark whose tag the
/// match holds, in the marks' order: a unit shows the first whose tag it holds, at the frame of
/// the match's tick, every icon of a mark at one frame (02-engine-core.md, A tag's mark may show
/// an icon).
#[derive(Resource, Debug, Default)]
pub(crate) struct TagIcons {
    marks: Vec<IconMark>,
    /// The icons shown, each with its mark's place in `marks`.
    shown: Vec<ShownIcon>,
}

/// A mark's icon: its tag, how many ticks each frame shows, a tick at least, and its frames.
#[derive(Debug)]
struct IconMark {
    tag: Tag,
    frame_ticks: u64,
    frames: Vec<IconFrame>,
    /// The frame its icons show now.
    at: usize,
}

/// A frame of an icon: its texture, the rectangle of it that it shows, in pixels, its material,
/// and whether its texture's coordinates fit the rectangle yet.
#[derive(Debug)]
struct IconFrame {
    image: Handle<Image>,
    rect: Rect,
    material: Handle<StandardMaterial>,
    fitted: bool,
}

/// An icon on a stand, and its mark's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ShownIcon {
    quad: Entity,
    mark: usize,
}

/// The drawn units whose tags changed, or that died.
type Retagged<'w, 's> = Query<
    'w,
    's,
    Entity,
    (
        With<Drawing>,
        Or<(Changed<UnitTags>, Added<Dead>)>,
        Allow<Unpredicted>,
    ),
>;

/// What an icon shows of each unit: its drawing, its tags and whether it is dead.
type Marked<'w, 's> =
    Query<'w, 's, (&'static Drawing, Option<&'static UnitTags>, Has<Dead>), Allow<Unpredicted>>;

/// The icons' quads.
type Quads<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut MeshMaterial3d<StandardMaterial>,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    With<TagIconQuad>,
>;

/// The texture coordinates of a quad that show `rect` of its texture of `size`, its pixels as
/// shares of the texture's.
fn frame_uv(rect: Rect, size: Vec2) -> Affine2 {
    Affine2::from_scale_angle_translation(rect.size() / size, 0.0, rect.min / size)
}

impl IconMark {
    /// The frame it shows at `tick`: a frame each `frame_ticks` from the match's start, in a
    /// loop, as Zero Hour's `Anim2D::tryNextFrame` steps a looping animation each
    /// `AnimationDelay` in logic frames.
    fn frame_at(&self, tick: Tick) -> usize {
        let steps = tick.get() / self.frame_ticks;
        let count = u64::try_from(self.frames.len()).expect("a count of frames fits a u64");
        usize::try_from(steps % count).expect("a frame's place fits a usize")
    }
}

impl TagIcons {
    /// Makes the material of each frame of the icon of each of the HUD file's marks whose tag
    /// the match holds, its texture of the mode's package, each frame shown for its `frame_ms` in
    /// ticks of the match's rate, rounded up, a tick at the least.
    pub(super) fn load(
        (hud, names, rate): (Res<'_, MatchHud>, Res<'_, MatchNames>, Res<'_, MatchRate>),
        assets: Res<'_, AssetServer>,
        mut materials: ResMut<'_, Assets<StandardMaterial>>,
        mut commands: Commands<'_, '_>,
    ) {
        let mut marks = Vec::new();
        for mark in &hud.0.tag_marks {
            let (Some(icon), Some(tag)) = (&mark.icon, names.tags().named(mark.tag.as_str()))
            else {
                continue;
            };
            let frame = |icon: &PanelIcon| {
                let path = PackageAssets::asset_path(PackageIndex::MODE, &icon.texture);
                let image: Handle<Image> = assets.load(AssetPath::from(path));
                let [left, top, right, bottom] = icon.rect.edges().map(f32::from);
                IconFrame {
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
            };
            let ticks = rate.duration(u64::from(icon.frame_ms()));
            marks.push(IconMark {
                tag,
                frame_ticks: ticks.expect("a u32 of milliseconds counts in ticks").get(),
                frames: icon.frames().iter().map(frame).collect(),
                at: 0,
            });
        }
        commands.insert_resource(Self {
            marks,
            shown: Vec::new(),
        });
    }

    /// Fits each frame's material to its rectangle once its texture loads, as a rectangle's share
    /// of its texture's size.
    pub(super) fn fit(
        mut icons: ResMut<'_, Self>,
        images: Res<'_, Assets<Image>>,
        mut materials: ResMut<'_, Assets<StandardMaterial>>,
    ) {
        let frames = icons.marks.iter_mut().flat_map(|mark| &mut mark.frames);
        for frame in frames.filter(|frame| !frame.fitted) {
            let Some(image) = images.get(&frame.image) else {
                continue;
            };
            if let Some(mut material) = materials.get_mut(&frame.material) {
                material.uv_transform = frame_uv(frame.rect, image.size_f32());
            }
            frame.fitted = true;
        }
    }

    /// Shows, on the stand of each drawn unit whose tags changed, that died or came back, or whose
    /// gauges are new, the icon of the first mark whose tag it holds, at its mark's frame, and hides it of a
    /// unit that holds none or is dead; then steps each mark's icons to the frame of the tick.
    pub(super) fn show(
        (mut icons, tick): (ResMut<'_, Self>, Res<'_, SimTick>),
        (retagged, newly, gauged): (Retagged<'_, '_>, NewlyGauged<'_, '_>, Roots<'_, '_>),
        mut revived: RemovedComponents<'_, '_, Dead>,
        units: Marked<'_, '_>,
        mut quads: Quads<'_, '_>,
        mut touched: Local<'_, Vec<Entity>>,
    ) {
        let icons = &mut *icons;
        let now = tick.start();
        let mut stepped = false;
        for mark in &mut icons.marks {
            let at = mark.frame_at(now);
            stepped |= at != mark.at;
            mark.at = at;
        }
        touched.clear();
        let new = newly.iter().map(|&DrawingOf(unit)| unit);
        touched.extend(retagged.iter().chain(new).chain(revived.read()));
        touched.sort_unstable();
        touched.dedup();
        for &unit in &*touched {
            let Ok((drawing, tags, dead)) = units.get(unit) else {
                continue;
            };
            let quad = gauged
                .get(drawing.root())
                .ok()
                .and_then(|gauged| gauged.stand)
                .and_then(|parts| parts.icon);
            let Some(quad) = quad else {
                continue;
            };
            let tags = tags.map_or_else(TagSet::default, |tags| tags.tags);
            let mark = (icons.marks.iter())
                .position(|mark| tags.contains(mark.tag))
                .filter(|_| !dead);
            icons.shown.retain(|shown| shown.quad != quad);
            let Ok((material, place, mut visibility)) = quads.get_mut(quad) else {
                continue;
            };
            match mark {
                Some(mark) => {
                    icons.shown.push(ShownIcon { quad, mark });
                    Self::draw(&icons.marks[mark], (material, place));
                    visibility.set_if_neq(Visibility::Inherited);
                }
                None => {
                    visibility.set_if_neq(Visibility::Hidden);
                }
            }
        }
        if !stepped {
            return;
        }
        // A quad whose stand went takes its icon off the list.
        icons.shown.retain(|shown| {
            let Ok((material, place, _)) = quads.get_mut(shown.quad) else {
                return false;
            };
            Self::draw(&icons.marks[shown.mark], (material, place));
            true
        });
    }

    /// Gives a quad its mark's frame: its material, and its place and size, of its rectangle's
    /// pixels.
    fn draw(
        mark: &IconMark,
        (mut material, mut place): (
            Mut<'_, MeshMaterial3d<StandardMaterial>>,
            Mut<'_, Transform>,
        ),
    ) {
        let frame = &mark.frames[mark.at];
        if material.0 != frame.material {
            material.0 = frame.material.clone();
        }
        let size = frame.rect.size();
        place.set_if_neq(Layout::tag_icon(size.x, size.y));
    }
}

#[cfg(test)]
mod tests;
