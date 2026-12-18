use std::num::NonZeroU16;

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, Single};
use bevy::math::Vec2;
use bevy::ui::{Node, PositionType, Val};
use bevy::window::{PrimaryWindow, Window};
use campfire_client_files::{LayoutFile, WindowKind};

use crate::window_layouts::drawn_list::DrawnList;
use crate::window_layouts::drawn_window::DrawnWindow;
use crate::window_layouts::layout_fit::{LayoutAnchor, LayoutFit};
use crate::window_layouts::layout_radio::LayoutRadio;
use crate::window_layouts::layout_sources::LayoutSources;
use crate::window_layouts::window_parts::WindowParts;

/// A layout the client draws, on its root: its size, each window's entity by its place among the
/// layout's, and the fit and the window's texels to a pixel it last drew at, none before its first;
/// it stands centered unless its root holds another anchor (02-engine-core.md, A window layout is
/// client data).
#[derive(Component, Debug)]
#[require(LayoutAnchor)]
pub(crate) struct DrawnLayout {
    size: [NonZeroU16; 2],
    windows: Box<[Entity]>,
    fitted: Option<Fitted>,
}

/// The fit a layout drew at, and the window's physical pixels to a logical one then.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fitted {
    fit: LayoutFit,
    scale_factor: f32,
}

impl DrawnLayout {
    /// Spawns `layout`, each window under its parent, its root's, each radio button of its group
    /// in it, unfitted until its first frame lays it; gives the root.
    pub(crate) fn spawn(
        commands: &mut Commands<'_, '_>,
        layout: &LayoutFile,
        sources: LayoutSources<'_>,
    ) -> Entity {
        let node = Node {
            position_type: PositionType::Absolute,
            ..Node::default()
        };
        let root = commands.spawn(node).id();
        let placed = layout.windows();
        let mut windows = Vec::with_capacity(placed.len());
        for window in placed {
            let (parent, parent_rect) = match window.parent {
                Some(at) => {
                    let at = usize::from(at);
                    (windows[at], Some(placed[at].rect))
                }
                None => (root, None),
            };
            let entity = DrawnWindow::spawn(commands, window, parent_rect, parent, sources);
            if let WindowKind::RadioButton(radio) = &window.kind {
                let group = radio.group;
                commands.entity(entity).insert(LayoutRadio {
                    layout: root,
                    group,
                });
            }
            windows.push(entity);
        }
        commands.entity(root).insert(Self {
            size: layout.size(),
            windows: windows.into_boxed_slice(),
            fitted: None,
        });
        root
    }

    /// The entity of the window at `place` among the layout's.
    pub(crate) fn window(&self, place: usize) -> Entity {
        self.windows[place]
    }

    /// Has its next fit lay every window again, as a screen moved one.
    pub(crate) const fn refit(&mut self) {
        self.fitted = None;
    }

    /// Fits each layout to the primary window, as it spawns and as the window's size or its
    /// pixels change: its root's place and size, and each window's parts at its scale.
    pub(crate) fn fit(
        window: Option<Single<'_, '_, &Window, With<PrimaryWindow>>>,
        mut layouts: Query<'_, '_, (Entity, &mut Self, &LayoutAnchor)>,
        mut windows: Query<'_, '_, (&DrawnWindow, Option<&mut DrawnList>)>,
        mut parts: WindowParts<'_, '_>,
    ) {
        let Some(window) = window else {
            return;
        };
        let resolution = &window.resolution;
        let size = Vec2::new(resolution.width(), resolution.height());
        for (root, mut layout, &anchor) in &mut layouts {
            let fitted = Fitted {
                fit: LayoutFit::of(size, layout.size, anchor),
                scale_factor: resolution.scale_factor(),
            };
            if layout.fitted == Some(fitted) {
                continue;
            }
            let LayoutFit { scale, offset } = fitted.fit;
            let [width, height] = layout.size.map(|edge| f32::from(edge.get()) * scale);
            let mut node = parts.node(root).expect("a layout's root is a node");
            node.left = Val::Px(offset.x);
            node.top = Val::Px(offset.y);
            node.width = Val::Px(width);
            node.height = Val::Px(height);
            for &entity in &layout.windows {
                let (drawn, list) = windows.get_mut(entity).expect("a layout's window is drawn");
                drawn.fit(entity, scale, fitted.scale_factor, &mut parts);
                if let Some(mut list) = list {
                    list.fit(scale, &mut parts);
                }
            }
            layout.fitted = Some(fitted);
        }
    }
}

#[cfg(test)]
pub(crate) mod samples {
    use std::num::NonZeroU16;

    use bevy::ecs::entity::Entity;

    use crate::window_layouts::drawn_layout::DrawnLayout;

    impl DrawnLayout {
        /// Its layout's size, by which a test tells its layouts apart.
        pub(crate) const fn size(&self) -> [NonZeroU16; 2] {
            self.size
        }

        /// Each window's entity, by its place among the layout's.
        pub(crate) fn windows(&self) -> &[Entity] {
            &self.windows
        }
    }
}
