//! How a scene of the match stands on the player's screen (03-game-scripting.md, A scene takes the
//! screen).

use std::time::Duration;

use bevy::app::{App, Plugin, Startup, Update};
use bevy::asset::embedded_asset;
use bevy::camera::Camera3d;
use bevy::camera::visibility::RenderLayers;
use bevy::color::{Alpha, Color};
use bevy::core_pipeline::fullscreen_material::FullscreenMaterialPlugin;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{Allow, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::{resource_exists, resource_exists_and_changed};
use bevy::ecs::system::{Commands, Query, Res, ResMut, Single};
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::time::Time;
use bevy::ui::{BackgroundColor, Display, GlobalZIndex, Node, PositionType, Val};
use bevy::window::{PrimaryWindow, Window};
use campfire_mode::{MatchStage, StageFade};
use campfire_sim::{MatchRate, Unpredicted};

use crate::ui_style::PanelRoot;
use crate::view::scene_view::gray_view::GrayView;
use crate::view::scene_view::held_input::HeldInput;
use crate::view::scene_view::map_sky::ShownSky;
use crate::view::screen_fade::{ScreenFadePlugin, ShownFade};
use crate::view::view_clock::ViewClock;
use crate::view::view_systems::ViewSystems;

mod gray_view;
mod held_input;
mod map_sky;

/// Shows the match's stage: its letterbox's bars above and below the view, the panels out of it,
/// the world in shades of gray, the marks over units hidden, as a fade hides them too, the map's
/// sky, and the player's input held until the scene gives it back or the match ends.
#[derive(Debug)]
pub(crate) struct SceneViewPlugin;

/// How far each part of the stage that fades has come, from 0, none, to 1, whole.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
struct StageShares {
    letterbox: f32,
    gray: f32,
}

/// A bar of the letterbox.
#[derive(Component, Debug, Clone, Copy)]
struct LetterboxBar;

/// The layer of every mark drawn over the world, which the match's camera draws but while a scene
/// hides them (03-game-scripting.md, A scene takes the screen).
pub(crate) const MARKS: RenderLayers = RenderLayers::layer(1);
/// The height of the letterbox's view over its width.
const LETTERBOX_ASPECT: f32 = 9.0 / 16.0;
/// Over the match's fade, which is the lowest, and under every node of the HUD.
const OVER_FADE: GlobalZIndex = GlobalZIndex(i32::MIN + 1);

/// The match's stage, once a scene changed it.
pub(super) type MatchStages<'w, 's> = Query<'w, 's, &'static MatchStage, Allow<Unpredicted>>;

impl Plugin for SceneViewPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "gray.wesl");
        app.add_plugins(FullscreenMaterialPlugin::<GrayView>::default());
        app.init_resource::<StageShares>();
        HeldInput::add(app);
        app.add_systems(Startup, (Self::spawn_bars, ShownSky::load));
        app.add_systems(
            Update,
            (
                StageShares::step.run_if(resource_exists::<MatchRate>),
                Self::draw_bars,
                Self::show_panels,
                Self::show_marks,
                ShownSky::show.run_if(resource_exists::<ShownSky>),
                Self::draw_gray.run_if(resource_exists_and_changed::<StageShares>),
            )
                .chain()
                .after(ViewSystems)
                .after(ScreenFadePlugin::draw),
        );
    }
}

impl SceneViewPlugin {
    /// Spawns the letterbox's bars at the window's top and bottom, of no height, which no pointer
    /// picks.
    fn spawn_bars(mut commands: Commands<'_, '_>) {
        for (top, bottom) in [(Val::ZERO, Val::Auto), (Val::Auto, Val::ZERO)] {
            commands.spawn((
                LetterboxBar,
                Node {
                    position_type: PositionType::Absolute,
                    top,
                    bottom,
                    width: Val::Percent(100.0),
                    height: Val::ZERO,
                    ..Node::default()
                },
                BackgroundColor(Color::NONE),
                OVER_FADE,
                Pickable::IGNORE,
            ));
        }
    }

    /// Draws the bars over what of the window lies above and below a view of `LETTERBOX_ASPECT`,
    /// as dark as the letterbox has come, as `W3DDisplay::renderLetterBox` fades them in.
    fn draw_bars(
        shares: Res<'_, StageShares>,
        window: Option<Single<'_, '_, &Window, With<PrimaryWindow>>>,
        mut bars: Query<'_, '_, (&mut Node, &mut BackgroundColor), With<LetterboxBar>>,
    ) {
        let size = window.map_or(Vec2::ZERO, |window| window.size());
        let height = Val::Px(bar_height(size));
        let color = BackgroundColor(Color::BLACK.with_alpha(shares.letterbox));
        for (mut node, mut drawn) in &mut bars {
            if node.height != height {
                node.height = height;
            }
            drawn.set_if_neq(color);
        }
    }

    /// Takes the panels out of the layout while the letterbox is on, and puts them back at once as
    /// it ends, as `doLetterBoxMode` hides and shows the control bar.
    fn show_panels(
        stages: MatchStages<'_, '_>,
        mut panels: Query<'_, '_, &mut Node, With<PanelRoot>>,
    ) {
        let hidden = stages.single().is_ok_and(|stage| stage.letterbox.on);
        let display = if hidden { Display::None } else { Display::Flex };
        for mut panel in &mut panels {
            if panel.display != display {
                panel.display = display;
            }
        }
    }

    /// Shows the layer of the marks over units, but while a scene hides them or the match's fade
    /// is drawn, as `Drawable::drawIconUI` draws none then.
    fn show_marks(
        stages: MatchStages<'_, '_>,
        fade: Option<Res<'_, ShownFade>>,
        cameras: Query<'_, '_, (Entity, Option<&RenderLayers>), With<Camera3d>>,
        mut commands: Commands<'_, '_>,
    ) {
        let hidden = stages.single().is_ok_and(|stage| stage.marks_hidden)
            || fade.is_some_and(|fade| fade.is_drawn());
        let world = RenderLayers::default();
        let layers = if hidden { world } else { world.union(&MARKS) };
        for (camera, drawn) in &cameras {
            if drawn != Some(&layers) {
                commands.entity(camera).insert(layers.clone());
            }
        }
    }

    /// Draws the world in gray as far as the gray has come, with no pass of it at none.
    fn draw_gray(
        shares: Res<'_, StageShares>,
        cameras: Query<'_, '_, Entity, With<Camera3d>>,
        mut commands: Commands<'_, '_>,
    ) {
        for camera in &cameras {
            let mut camera = commands.entity(camera);
            if shares.gray > 0.0 {
                camera.insert(GrayView::new(shares.gray));
            } else {
                camera.remove::<GrayView>();
            }
        }
    }
}

impl StageShares {
    /// Brings each part that fades nearer to where the match's stage turned it, by the frame's
    /// time of the match's clock.
    fn step(
        (time, rate): (Res<'_, Time<ViewClock>>, Res<'_, MatchRate>),
        stages: MatchStages<'_, '_>,
        mut shares: ResMut<'_, Self>,
    ) {
        let stage = stages.single().copied().unwrap_or_default();
        let passed = time.delta();
        let near = |share, fade: StageFade| nearer(share, fade.on, passed, rate.lasts(fade.lasts));
        let next = Self {
            letterbox: near(shares.letterbox, stage.letterbox),
            gray: near(shares.gray, stage.gray),
        };
        shares.set_if_neq(next);
    }
}

/// `share` moved to 1 when `on`, to 0 when not, as far as `passed` goes of the `lasts` the whole
/// way takes; all the way for one of no time.
fn nearer(share: f32, on: bool, passed: Duration, lasts: Duration) -> f32 {
    let end = f32::from(u8::from(on));
    if lasts.is_zero() {
        return end;
    }
    let step = passed.div_duration_f32(lasts);
    share + (end - share).clamp(-step, step)
}

/// The height in pixels of each bar of the letterbox in a window of `size`: half of what is left
/// of it past a view of `LETTERBOX_ASPECT`, none in one as wide or wider.
fn bar_height(size: Vec2) -> f32 {
    ((size.y - size.x * LETTERBOX_ASPECT) / 2.0).max(0.0)
}

#[cfg(test)]
mod tests;
