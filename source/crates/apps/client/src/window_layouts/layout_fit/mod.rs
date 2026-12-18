use std::num::NonZeroU16;

use bevy::ecs::component::Component;
use bevy::math::Vec2;

/// How a layout fits a window: the one factor that scales it whole into the window, and where its
/// top left corner stands in it, in the window's logical pixels, so it stands as its anchor sets
/// it (02-engine-core.md, A layout keeps its shape).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LayoutFit {
    pub(crate) scale: f32,
    pub(crate) offset: Vec2,
}

/// Where a layout stands in its window, on its root: centered, as a screen stands; on its bottom,
/// centered across, as the control bar stands; or in its bottom right corner, as the powers'
/// shortcut bar stands on the window's right edge (02-engine-core.md, The bar keeps its shape on
/// the window's bottom; 02-engine-core.md, The powers' shortcut bar).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum LayoutAnchor {
    #[default]
    Center,
    Bottom,
    BottomRight,
}

impl LayoutFit {
    /// The fit of a layout of `size` in a window of `window`, the smaller of the two axes'
    /// factors, standing as `anchor` sets it.
    pub(crate) fn of(window: Vec2, size: [NonZeroU16; 2], anchor: LayoutAnchor) -> Self {
        let size = Vec2::new(f32::from(size[0].get()), f32::from(size[1].get()));
        let scale = (window / size).min_element();
        let room = window - size * scale;
        let offset = match anchor {
            LayoutAnchor::Center => room / 2.0,
            LayoutAnchor::Bottom => Vec2::new(room.x / 2.0, room.y),
            LayoutAnchor::BottomRight => room,
        };
        Self { scale, offset }
    }
}

#[cfg(test)]
mod tests;
