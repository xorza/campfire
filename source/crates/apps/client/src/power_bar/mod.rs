use bevy::app::{App, Plugin, Startup, Update};
use bevy::asset::{AssetPath, AssetServer, Handle};
use bevy::camera::visibility::Visibility;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::{QueryData, With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::resource_added;
use bevy::ecs::system::{Commands, Query, Res, ResMut, Single};
use bevy::image::Image;
use bevy::math::Rect;
use bevy::ui::widget::{ImageNode, NodeImageMode};
use bevy::ui::{BackgroundColor, ComputedNode, Node, PositionType, UiRect, Val};
use campfire_client_files::{PanelIcon, PowerBar};
use campfire_production::PlayerPower;
use campfire_values::PackageIndex;

use crate::own_player::OwnPlayer;
use crate::ui_style::{BACK, PanelRoot};
use crate::view::bar_homes::{BarHomes, BarSystems};
use crate::view::float_num::FloatNum;
use crate::view::match_hud::MatchHud;
use crate::view::package_source::PackageAssets;
use crate::view::view_systems::ViewSystems;

/// The power bar, of a mode whose HUD file gives one: the player's power given as its fill, and its
/// power used as its needle, as `W3DPowerDraw` draws Zero Hour's (02-engine-core.md, The panel
/// shows the power bar); hidden until the player's power reaches the client; at the window's top,
/// or in the control bar's window of it once the bar lays (02-engine-core.md, The HUD's parts draw
/// in the bar's windows).
#[derive(Debug)]
pub(crate) struct PowerBarPlugin;

/// The bar's size in pixels: Zero Hour's 278 by 6 of its control bar at 800 by 600, at the panel's
/// scale of its cells, 56 to the game's 50.
const SIZE: [f32; 2] = [278.0 * 56.0 / 50.0, 6.0 * 56.0 / 50.0];

/// The bar's root, its fill, with the state whose tile it shows, and its needle.
#[derive(Component, Debug)]
struct BarRoot;

#[derive(Component, Debug)]
struct BarFill {
    shown: PowerState,
}

#[derive(Component, Debug)]
struct BarNeedle;

/// Which fill the bar shows: of power enough with room, within the margin of the power given, or
/// short.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PowerState {
    Enough,
    Near,
    Short,
}

/// Where the bar draws, in pixels from its left: its fill's end, and its needle's left edge, none
/// for no needle.
#[derive(Debug, Clone, Copy, PartialEq)]
struct BarDraw {
    fill: f32,
    needle: Option<f32>,
}

/// The widths `BarDraw::of` draws by, in pixels: the bar's, the shown fill's tile's and the
/// needle's.
#[derive(Debug, Clone, Copy)]
struct BarWidths {
    bar: f32,
    tile: f32,
    needle: f32,
}

impl Plugin for PowerBarPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, Self::spawn);
        app.add_systems(
            Update,
            (
                Self::move_in
                    .run_if(resource_added::<BarHomes>)
                    .after(BarSystems),
                Self::show.after(ViewSystems),
            )
                .chain(),
        );
    }
}

impl PowerBarPlugin {
    /// Spawns the bar, centred at the window's top, hidden, of a mode whose HUD file gives one.
    fn spawn(
        hud: Option<Res<'_, MatchHud>>,
        assets: Res<'_, AssetServer>,
        mut commands: Commands<'_, '_>,
    ) {
        let Some(bar) = hud.and_then(|hud| hud.0.power_bar.clone()) else {
            return;
        };
        let root = Node {
            position_type: PositionType::Absolute,
            top: Val::Px(12.0),
            left: Val::Percent(50.0),
            margin: UiRect::left(Val::Px(-SIZE[0] / 2.0)),
            width: Val::Px(SIZE[0]),
            height: Val::Px(SIZE[1]),
            ..Node::default()
        };
        let root = commands
            .spawn((
                root,
                BackgroundColor(BACK),
                Visibility::Hidden,
                PanelRoot,
                BarRoot,
            ))
            .id();
        let load = |icon: &PanelIcon| {
            let path = PackageAssets::asset_path(PackageIndex::MODE, &icon.texture);
            assets.load(AssetPath::from(path))
        };
        let rect = |icon: &PanelIcon| {
            let [left, top, right, bottom] = icon.rect.edges().map(f32::from);
            Rect::new(left, top, right, bottom)
        };
        let tile = |icon: &PanelIcon| FillTile {
            image: load(icon),
            rect: rect(icon),
        };
        let fills = bar.fills();
        let tiles = PowerTiles {
            enough: tile(&fills.enough),
            near: tile(&fills.near),
            short: tile(&fills.short),
        };
        let placed = |width: f32| Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            width: Val::Percent(width / SIZE[0] * 100.0),
            height: Val::Percent(100.0),
            ..Node::default()
        };
        let shown = PowerState::Enough;
        commands.spawn((
            tiles.of(shown).image_node(),
            placed(0.0),
            ChildOf(root),
            BarFill { shown },
        ));
        let needle = ImageNode {
            image: load(bar.needle()),
            rect: Some(rect(bar.needle())),
            image_mode: NodeImageMode::Stretch,
            ..ImageNode::default()
        };
        commands.spawn((
            needle,
            placed(BarLook::scaled(rect(bar.needle()), SIZE[1])),
            Visibility::Hidden,
            ChildOf(root),
            BarNeedle,
        ));
        commands.insert_resource(BarLook {
            bar,
            tiles,
            size: SIZE,
        });
    }

    /// Moves the bar into the control bar's window of it, which it fills, at the window's size and
    /// on the bar's own images.
    fn move_in(
        homes: Res<'_, BarHomes>,
        look: Option<ResMut<'_, BarLook>>,
        root: Option<Single<'_, '_, (Entity, &mut Node), With<BarRoot>>>,
        mut commands: Commands<'_, '_>,
    ) {
        let (Some(mut look), Some(root)) = (look, root) else {
            return;
        };
        let (entity, mut node) = root.into_inner();
        *node = Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..Node::default()
        };
        look.size = homes.power_bar_size;
        commands
            .entity(entity)
            .remove::<BackgroundColor>()
            .insert(ChildOf(homes.power_bar));
    }

    /// Shows the bar once the player's power reaches the client: its fill to its given power, of
    /// its state's tile, and its needle at its used power.
    fn show(
        look: Option<Res<'_, BarLook>>,
        own: OwnPlayer<'_, '_>,
        root: Option<RootShown<'_, '_>>,
        mut fill: Query<'_, '_, FillParts, Without<BarNeedle>>,
        mut needle: NeedleNodes<'_, '_>,
    ) {
        let (Some(look), Some(root)) = (look, root) else {
            return;
        };
        let Some(power) = own.power() else {
            return;
        };
        let (mut shown, computed) = root.into_inner();
        shown.set_if_neq(Visibility::Inherited);
        let [width, height] = look.size;
        let percent = |at: f32| Val::Percent(at / width * 100.0);
        let state = PowerState::of(&look.bar, power);
        let tile = look.tiles.of(state);
        let widths = BarWidths {
            bar: width,
            tile: BarLook::scaled(tile.rect, height),
            needle: BarLook::scaled(look.needle(), height),
        };
        let draw = BarDraw::of(&look.bar, power, widths);
        if let Ok(mut fill) = fill.single_mut() {
            // A tile stands as tall as the bar drawn, in physical pixels, at its own shape.
            let stretch = computed.size().y / tile.rect.height();
            fill.show(percent(draw.fill), state, tile, stretch);
        }
        if let Ok((mut node, mut shown)) = needle.single_mut() {
            match draw.needle {
                Some(left) => {
                    let left = percent(left);
                    if node.left != left {
                        node.left = left;
                    }
                    shown.set_if_neq(Visibility::Inherited);
                }
                None => {
                    shown.set_if_neq(Visibility::Hidden);
                }
            }
        }
    }
}

/// Whether the bar's root shows, and its size drawn.
type RootShown<'w, 's> = Single<
    'w,
    's,
    (&'static mut Visibility, &'static ComputedNode),
    (With<BarRoot>, Without<BarNeedle>),
>;

/// The fill's node, its image and the state it shows, to change.
#[derive(QueryData, Debug)]
#[query_data(mutable, derive(Debug))]
struct FillParts {
    node: &'static mut Node,
    image: &'static mut ImageNode,
    fill: &'static mut BarFill,
}

impl FillPartsItem<'_, '_> {
    /// Draws the fill `width` wide, of `tile`, the tile of `state`, each tile `stretch` times its
    /// texels: the tile changes when the fill shows another state's, whatever the two tiles'
    /// rectangles.
    fn show(&mut self, width: Val, state: PowerState, tile: &FillTile, stretch: f32) {
        if self.node.width != width {
            self.node.width = width;
        }
        if self.fill.shown != state {
            self.image.image = tile.image.clone();
            self.image.rect = Some(tile.rect);
            self.fill.shown = state;
        }
        let mode = FillTile::mode(stretch);
        if self.image.image_mode != mode {
            self.image.image_mode = mode;
        }
    }
}

/// The needle's node and whether it shows.
type NeedleNodes<'w, 's> = Query<
    'w,
    's,
    (&'static mut Node, &'static mut Visibility),
    (With<BarNeedle>, Without<BarRoot>),
>;

/// The match's power bar, as its HUD file gives it, its fill's tiles, loaded as it spawned, and its
/// size in the units its fill and its needle stand in: its own pixels in the window's corner, its
/// layout's in the control bar's window.
#[derive(Resource, Debug)]
struct BarLook {
    bar: PowerBar,
    tiles: PowerTiles,
    size: [f32; 2],
}

impl BarLook {
    /// The needle's rectangle in its texture.
    fn needle(&self) -> Rect {
        let [left, top, right, bottom] = self.bar.needle().rect.edges().map(f32::from);
        Rect::new(left, top, right, bottom)
    }

    /// The width of an image of `rect` drawn `height` tall, at its own shape.
    fn scaled(rect: Rect, height: f32) -> f32 {
        rect.width() * height / rect.height()
    }
}

/// The fill's tile of each state.
#[derive(Debug)]
struct PowerTiles {
    enough: FillTile,
    near: FillTile,
    short: FillTile,
}

/// A tile the fill repeats: its texture and its rectangle in it.
#[derive(Debug)]
struct FillTile {
    image: Handle<Image>,
    rect: Rect,
}

impl PowerTiles {
    const fn of(&self, state: PowerState) -> &FillTile {
        match state {
            PowerState::Enough => &self.enough,
            PowerState::Near => &self.near,
            PowerState::Short => &self.short,
        }
    }
}

impl FillTile {
    /// The fill's image of this tile, repeated along the bar, at its texels until its first draw.
    fn image_node(&self) -> ImageNode {
        ImageNode {
            image: self.image.clone(),
            rect: Some(self.rect),
            image_mode: Self::mode(1.0),
            ..ImageNode::default()
        }
    }

    /// The fill's mode: its tile repeated along the bar, each `stretch` times its texels wide.
    const fn mode(stretch: f32) -> NodeImageMode {
        NodeImageMode::Tiled {
            tile_x: true,
            tile_y: false,
            stretch_value: stretch,
        }
    }
}

impl PowerState {
    /// The state of `power` on `bar`: short when the use passes the power given, near when it
    /// lies within the bar's margin below it or at it.
    fn of(bar: &PowerBar, power: PlayerPower) -> Self {
        let (given, used) = (power.given().float(), power.used().float());
        #[expect(
            clippy::cast_precision_loss,
            reason = "a margin of a few units of power is exact in f32"
        )]
        let margin = bar.margin() as f32;
        if used > given {
            Self::Short
        } else if used > given - margin {
            Self::Near
        } else {
            Self::Enough
        }
    }
}

impl BarDraw {
    /// Where a bar of `bar`'s look and of `widths` draws `power`, as `W3DPowerDraw` does: the
    /// given power's length is its logarithm of the bar's base over its intervals of the width,
    /// at most the width; the fill draws whole tiles to it and one more, cut at the bar's end;
    /// the needle stands centred at the used power's length, a use of 1 taken as 1.5, as
    /// `log₇(1)` shows nothing, at most at the bar's end and at least at its start, and is none
    /// when the fill reached the bar's end or drew nothing and the use's length is none.
    fn of(bar: &PowerBar, power: PlayerPower, widths: BarWidths) -> Self {
        let (given, used) = (power.given().float(), power.used().float());
        let per_interval = widths.bar / bar.intervals().float();
        let base = f32::from(bar.base()).ln();
        let length = |value: f32| value.ln() / base * per_interval;
        let range = length(given).min(widths.bar);
        let (fill, rest) = if range > 0.0 {
            let whole = (range / widths.tile).floor() * widths.tile;
            let rest = widths.bar - whole;
            (whole + rest.min(widths.tile).max(0.0), rest)
        } else {
            (0.0, range)
        };
        #[expect(clippy::float_cmp, reason = "a use of exactly 1, as the game tests it")]
        let needled = if used == 1.0 { 1.5 } else { used };
        let at = length(needled);
        let needle = if rest <= 0.0 && at <= 0.0 {
            None
        } else if at >= widths.bar {
            Some(widths.bar - widths.needle)
        } else {
            Some((at - widths.needle / 2.0).max(0.0))
        };
        Self { fill, needle }
    }
}

#[cfg(test)]
mod tests;
