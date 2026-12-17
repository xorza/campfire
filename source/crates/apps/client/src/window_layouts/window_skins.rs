use bevy::camera::visibility::Visibility;
use bevy::color::Color;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::{Commands, Query};
use bevy::ui::widget::{ImageNode, NodeImageMode};
use bevy::ui::{BackgroundColor, BorderColor, FlexDirection, Node, PositionType, UiRect, Val};
use campfire_client_files::{ByState, WindowDraw};

use crate::window_layouts::layout_sources::LayoutSources;
use crate::window_layouts::window_parts::WindowParts;
use crate::window_layouts::window_state::WindowState;

/// A window's skins, each a child that draws one of its looks, and the sets of its looks, each
/// the skin it shows in each state (02-engine-core.md, What a window draws).
#[derive(Debug)]
pub(super) struct WindowSkins {
    skins: Vec<Skin>,
    looks: Vec<Looks>,
}

/// A set of a window's looks: the place among its skins of the skin each state shows, none for a
/// state that draws nothing, when its window is checked, unchecked, or either.
#[derive(Debug)]
struct Looks {
    when: LooksWhen,
    shown: ByState<Option<usize>>,
}

/// When a set of looks shows: always, or as its window is checked or not, as a check box's box
/// or a radio button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LooksWhen {
    Always,
    Unchecked,
    Checked,
}

/// A child of a window that draws one of its looks: a fill inside a border, an image, or a bar of
/// three images, whose ends stand at their images' widths, in the layout's pixels.
#[derive(Debug)]
struct Skin {
    entity: Entity,
    parts: SkinParts,
}

#[derive(Debug)]
enum SkinParts {
    Fill,
    Image,
    Bar {
        left: Entity,
        middle: Entity,
        right: Entity,
        ends: [f32; 2],
    },
}

/// The skins a window spawns as it spawns, each with the look it draws and the entity it draws
/// in, so a look several states share spawns once, and its sets of looks.
#[derive(Debug)]
pub(super) struct SkinsOf<'s> {
    skins: Vec<Skin>,
    drawn: Vec<(WindowDraw, Entity)>,
    looks: Vec<Looks>,
    sources: LayoutSources<'s>,
}

impl<'s> SkinsOf<'s> {
    /// None yet, of `sources`.
    pub(super) const fn new(sources: LayoutSources<'s>) -> Self {
        Self {
            skins: Vec::new(),
            drawn: Vec::new(),
            looks: Vec::new(),
            sources,
        }
    }

    /// The skins and the sets of looks it spawned.
    pub(super) fn finish(self) -> WindowSkins {
        WindowSkins {
            skins: self.skins,
            looks: self.looks,
        }
    }

    /// The sources its skins draw.
    pub(super) const fn sources(&self) -> LayoutSources<'s> {
        self.sources
    }

    /// Adds the set of looks `draws` that shows in `parent` when `when`.
    pub(super) fn add(
        &mut self,
        commands: &mut Commands<'_, '_>,
        when: LooksWhen,
        draws: &ByState<WindowDraw>,
        parent: Entity,
    ) {
        let shown = self.looks(commands, draws, parent);
        self.looks.push(Looks { when, shown });
    }

    /// The place among the skins of the skin each of `draws` shows in `parent`, each spawned as
    /// it first comes; none for a state that draws nothing.
    fn looks(
        &mut self,
        commands: &mut Commands<'_, '_>,
        draws: &ByState<WindowDraw>,
        parent: Entity,
    ) -> ByState<Option<usize>> {
        let mut of = |draw: &WindowDraw| -> Option<usize> {
            if *draw == WindowDraw::None {
                return None;
            }
            let seen = (self.drawn.iter()).position(|(seen, at)| seen == draw && *at == parent);
            if seen.is_some() {
                return seen;
            }
            let skin = Skin::spawn(commands, draw, parent, self.sources);
            self.skins.push(skin);
            self.drawn.push((draw.clone(), parent));
            Some(self.skins.len() - 1)
        };
        ByState {
            enabled: of(&draws.enabled),
            disabled: of(&draws.disabled),
            hilite: of(&draws.hilite),
        }
    }
}

impl WindowSkins {
    /// How many nodes draw it, each a child of its window or of a part of it.
    pub(super) const fn count(&self) -> usize {
        self.skins.len()
    }

    /// Draws its window `window` in every state with `image` alone, in place of its skins.
    pub(super) fn draw_image(
        &mut self,
        commands: &mut Commands<'_, '_>,
        window: Entity,
        image: ImageNode,
    ) {
        for skin in self.skins.drain(..) {
            commands.entity(skin.entity).despawn();
        }
        let node = Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..Node::default()
        };
        let entity = commands
            .spawn((node, image, Visibility::Hidden, ChildOf(window)))
            .id();
        self.skins.push(Skin {
            entity,
            parts: SkinParts::Image,
        });
        self.looks = vec![Looks {
            when: LooksWhen::Always,
            shown: ByState {
                enabled: Some(0),
                disabled: Some(0),
                hilite: Some(0),
            },
        }];
    }

    /// Sizes its skins at `scale` of their layout, their tiles at `scale_factor` of the window's
    /// physical pixels to a logical one, as a tile counts the physical pixels it covers.
    pub(super) fn fit(&self, scale: f32, scale_factor: f32, parts: &mut WindowParts<'_, '_>) {
        let px = |length: f32| Val::Px(length * scale);
        for skin in &self.skins {
            match skin.parts {
                SkinParts::Fill => {
                    if let Some(mut node) = parts.node(skin.entity) {
                        node.border = UiRect::all(px(1.0));
                    }
                }
                SkinParts::Image => {}
                SkinParts::Bar {
                    left,
                    middle,
                    right,
                    ends,
                } => {
                    for (end, width) in [(left, ends[0]), (right, ends[1])] {
                        if let Some(mut node) = parts.node(end) {
                            node.width = px(width);
                        }
                    }
                    if let Some(mut image) = parts.image(middle)
                        && let NodeImageMode::Tiled { stretch_value, .. } = &mut image.image_mode
                    {
                        *stretch_value = scale * scale_factor;
                    }
                }
            }
        }
    }

    /// Shows the skins of `state`, its window `checked` or not, and hides the rest.
    pub(super) fn show(
        &self,
        state: WindowState,
        checked: bool,
        shown: &mut Query<'_, '_, &mut Visibility>,
    ) {
        for (place, skin) in self.skins.iter().enumerate() {
            let showing = (self.looks.iter())
                .filter(|looks| looks.when.of(checked))
                .any(|looks| *state.of(&looks.shown) == Some(place));
            let mut visibility = shown.get_mut(skin.entity).expect("a skin is a node");
            visibility.set_if_neq(if showing {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }
}

impl Skin {
    /// Spawns the skin of `draw`, which draws something, as a child of `window`, a window or a
    /// part of one, over its whole rectangle.
    fn spawn(
        commands: &mut Commands<'_, '_>,
        draw: &WindowDraw,
        window: Entity,
        sources: LayoutSources<'_>,
    ) -> Self {
        let whole = Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..Node::default()
        };
        let entity = commands.spawn((Visibility::Hidden, ChildOf(window))).id();
        let parts = match draw {
            WindowDraw::None => unreachable!("a skin draws something"),
            WindowDraw::Fill { color, border } => {
                commands.entity(entity).insert((
                    whole,
                    BackgroundColor(srgba(*color)),
                    BorderColor::all(srgba(*border)),
                ));
                SkinParts::Fill
            }
            WindowDraw::Image(icon) => {
                let image = sources.image(icon, NodeImageMode::Stretch);
                commands.entity(entity).insert((whole, image));
                SkinParts::Image
            }
            WindowDraw::Bar {
                left,
                middle,
                right,
            } => {
                commands.entity(entity).insert(Node {
                    flex_direction: FlexDirection::Row,
                    ..whole
                });
                let tiled = NodeImageMode::Tiled {
                    tile_x: true,
                    tile_y: false,
                    stretch_value: 1.0,
                };
                let [left_end, middle, right_end] = [
                    (left, NodeImageMode::Stretch, 0.0),
                    (middle, tiled, 1.0),
                    (right, NodeImageMode::Stretch, 0.0),
                ]
                .map(|(icon, mode, grow)| {
                    let node = Node {
                        height: Val::Percent(100.0),
                        flex_grow: grow,
                        flex_shrink: grow,
                        ..Node::default()
                    };
                    let image = sources.image(icon, mode);
                    commands.spawn((node, image, ChildOf(entity))).id()
                });
                SkinParts::Bar {
                    left: left_end,
                    middle,
                    right: right_end,
                    ends: [left, right].map(|icon| {
                        let [left, _, right, _] = icon.rect.edges();
                        f32::from(right - left)
                    }),
                }
            }
        };
        Self { entity, parts }
    }
}

impl LooksWhen {
    /// Whether looks of it show in a window `checked`, or not.
    const fn of(self, checked: bool) -> bool {
        match self {
            Self::Always => true,
            Self::Unchecked => !checked,
            Self::Checked => checked,
        }
    }
}

/// The color of `channels`, sRGB with its alpha.
pub(super) const fn srgba([r, g, b, a]: [u8; 4]) -> Color {
    Color::srgba_u8(r, g, b, a)
}
