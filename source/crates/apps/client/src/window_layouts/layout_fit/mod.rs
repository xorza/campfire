use std::num::NonZeroU16;

use bevy::math::Vec2;

/// How a layout fits a window: the one factor that scales it whole into the window, and where its
/// top left corner stands in it, in the window's logical pixels, so it stands centered
/// (02-engine-core.md, A layout keeps its shape).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LayoutFit {
    pub(crate) scale: f32,
    pub(crate) offset: Vec2,
}

impl LayoutFit {
    /// The fit of a layout of `size` in a window of `window`, the smaller of the two axes'
    /// factors.
    pub(crate) fn of(window: Vec2, size: [NonZeroU16; 2]) -> Self {
        let size = Vec2::new(f32::from(size[0].get()), f32::from(size[1].get()));
        let scale = (window / size).min_element();
        Self {
            scale,
            offset: (window - size * scale) / 2.0,
        }
    }
}

#[cfg(test)]
mod tests;
