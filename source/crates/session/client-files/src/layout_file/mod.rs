use std::num::NonZeroU16;

use campfire_common::DeclaredName;
use campfire_values::{PackagePath, TextId};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::client_file::{ClientFile, ClientFormat};
use crate::client_path;
use crate::error::LayoutError;
use crate::layout_file::window_kind::WindowKind;
use crate::panel_icon::PanelIcon;
use crate::pixel_rect::PixelRect;

pub(crate) mod window_kind;

/// A package's `client/layouts/<name>.toml`: a screen's windows, a tree of them, each its
/// rectangle in the layout's size, its kind, what it draws in each state, its text and whether it
/// starts hidden or disabled, which the client draws scaled to its window and its screens bind by
/// name (02-engine-core.md, A window layout is client data). Each window comes after its parent.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LayoutFile {
    size: [NonZeroU16; 2],
    windows: Vec<LayoutWindow>,
}

/// A window of a layout: its name, if a screen binds it, the place of its parent among the
/// layout's windows, none for a root, its rectangle in the layout's size, its kind, what it draws
/// in each state, its text, and whether it starts hidden, which hides its children too, or
/// disabled, which draws its disabled look, and whether the pointer passes through it to what lies
/// under, as a window of Zero Hour's `NOINPUT` takes no input.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutWindow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<DeclaredName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u16>,
    pub rect: PixelRect,
    #[serde(default, skip_serializing_if = "WindowKind::is_plain")]
    pub kind: WindowKind,
    #[serde(default, skip_serializing_if = "ByState::is_default")]
    pub draws: ByState<WindowDraw>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<WindowText>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub disabled: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub passes: bool,
}

/// One of each state of a window: enabled, disabled, and highlighted, as the pointer over a button
/// highlights it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ByState<T> {
    pub enabled: T,
    pub disabled: T,
    pub hilite: T,
}

/// What a window draws in a state: nothing; a fill of a color in sRGB with its alpha inside a
/// border a pixel wide of another; an image stretched over the window; or a bar of three images,
/// its ends at their widths and its middle between them, as a button draws (02-engine-core.md, What
/// a window draws).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum WindowDraw {
    #[default]
    None,
    Fill {
        color: [u8; 4],
        border: [u8; 4],
    },
    Image(PanelIcon),
    Bar {
        left: PanelIcon,
        middle: PanelIcon,
        right: PanelIcon,
    },
}

/// A window's text: the package's text `id`, none for a text its screen gives; the font's size in
/// the layout's pixels; where it stands in its window, always at its middle from top to bottom;
/// how far its shadow falls, right and down, in the layout's pixels; and its color and its
/// shadow's in each state, in sRGB with their alpha.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowText {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<TextId>,
    pub size: f32,
    pub align: TextAlign,
    pub shadow_offset: [i16; 2],
    pub colors: ByState<TextColor>,
}

/// Where a text stands across its window: at its center, or past a margin, in the layout's pixels,
/// from its left edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    Centered,
    Left(u16),
}

/// A text's color and its shadow's, in sRGB with their alpha.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextColor {
    pub color: [u8; 4],
    pub shadow: [u8; 4],
}

impl LayoutFile {
    /// The most windows a layout holds, each a place a `u16` names.
    pub const MOST: usize = 1 << u16::BITS;

    /// Where a mode's package holds the layout `name`.
    pub fn path(name: &DeclaredName) -> PackagePath {
        client_path::parse(&format!("client/layouts/{name}.toml"))
    }

    /// The layout of `windows` in a size of `size`; an error for no window, more than `MOST`, a
    /// window whose parent does not come before it, a name two windows take, a text's size that is
    /// not finite and above 0, a slider whose least value is not below its most, a list of no
    /// column, a column of no width or columns wider than its rows, or no text for its rows, and a
    /// slider or a scroll bar that pages none or more than all of its range.
    pub fn new(size: [NonZeroU16; 2], windows: Vec<LayoutWindow>) -> Result<Self, LayoutError> {
        if windows.is_empty() {
            return Err(LayoutError::NoWindow);
        }
        if windows.len() > Self::MOST {
            return Err(LayoutError::TooMany(windows.len()));
        }
        for (at, window) in windows.iter().enumerate() {
            if let Some(parent) = window.parent
                && usize::from(parent) >= at
            {
                return Err(LayoutError::ParentAfter(at));
            }
            if let Some(name) = &window.name
                && windows[..at]
                    .iter()
                    .any(|before| before.name.as_ref() == Some(name))
            {
                return Err(LayoutError::Twice(name.clone()));
            }
            if let Some(text) = &window.text
                && !(text.size.is_finite() && text.size > 0.0)
            {
                return Err(LayoutError::TextSize(at));
            }
            match &window.kind {
                WindowKind::Slider(slider) if slider.least >= slider.most => {
                    return Err(LayoutError::SliderRange(at));
                }
                WindowKind::Slider(slider) if !(1..=100).contains(&slider.page_percent) => {
                    return Err(LayoutError::Page(at));
                }
                WindowKind::ListBox(list) if !list.columns_fit() => {
                    return Err(LayoutError::Columns(at));
                }
                WindowKind::ComboBox(combo) if !combo.list.columns_fit() => {
                    return Err(LayoutError::Columns(at));
                }
                WindowKind::ListBox(list) if !list.pages() => {
                    return Err(LayoutError::Page(at));
                }
                WindowKind::ComboBox(combo) if !combo.list.pages() => {
                    return Err(LayoutError::Page(at));
                }
                WindowKind::ListBox(_) | WindowKind::ComboBox(_) if window.text.is_none() => {
                    return Err(LayoutError::ListText(at));
                }
                _ => {}
            }
        }
        Ok(Self { size, windows })
    }

    /// Its size in pixels, its width and its height, which its windows' rectangles are in.
    pub const fn size(&self) -> [NonZeroU16; 2] {
        self.size
    }

    /// Its windows, each after its parent.
    pub fn windows(&self) -> &[LayoutWindow] {
        &self.windows
    }

    /// The place of the window `name`; none when no window takes it.
    pub fn place_of(&self, name: &str) -> Option<usize> {
        (self.windows.iter())
            .position(|window| window.name.as_ref().map(DeclaredName::as_str) == Some(name))
    }
}

impl<T: Default + PartialEq> ByState<T> {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Whether `value` is false, which a field of a flag leaves out.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's `skip_serializing_if` passes the field by reference"
)]
const fn is_false(value: &bool) -> bool {
    !*value
}

/// A package's file is untrusted, so a layout `new` refuses fails to read.
impl<'de> Deserialize<'de> for LayoutFile {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            size: [NonZeroU16; 2],
            windows: Vec<LayoutWindow>,
        }
        let Fields { size, windows } = Fields::deserialize(deserializer)?;
        Self::new(size, windows).map_err(D::Error::custom)
    }
}

impl ClientFile for LayoutFile {
    const FORMAT: ClientFormat = ClientFormat::Toml;
}

#[cfg(test)]
mod tests;
