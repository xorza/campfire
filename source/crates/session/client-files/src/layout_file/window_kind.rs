use std::num::NonZeroU16;

use serde::{Deserialize, Serialize};

use crate::layout_file::{ByState, WindowDraw};
use crate::panel_icon::PanelIcon;

/// What a window is: a plain window, which draws and holds others; a button, which the pointer
/// highlights and presses; or a widget, each with what it draws past its window's own looks and
/// its data (02-engine-core.md, A widget is a kind of window).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowKind {
    #[default]
    Plain,
    Button,
    CheckBox(Box<CheckBox>),
    RadioButton(Box<RadioButton>),
    Slider(Box<Slider>),
    EntryField(EntryField),
    ListBox(Box<ListBox>),
    ComboBox(Box<ComboBox>),
}

/// A check box: its box, a square at its left edge, of its window's height less `inset` pixels
/// above and below and `inset` down from its top, in each state unchecked and checked; its own
/// looks draw under it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckBox {
    pub unchecked: ByState<WindowDraw>,
    pub checked: ByState<WindowDraw>,
    pub inset: u16,
}

/// A radio button: its group, a number of its layout's, whose one button is checked at a time,
/// and what it draws checked, in every state; its own looks draw it unchecked (02-engine-core.md,
/// Radio buttons choose by group).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RadioButton {
    pub group: u16,
    pub checked: WindowDraw,
}

/// A slider across its window: its least and its most value, its thumb's width and height,
/// which a drag moves, the share of its range in percent a click off its thumb steps toward the
/// click, and its row of boxes (02-engine-core.md, A slider is a row of boxes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slider {
    pub least: i32,
    pub most: i32,
    pub thumb: [NonZeroU16; 2],
    pub page_percent: u8,
    pub boxes: SliderBoxes,
}

/// A slider's row of square boxes, each its filled image's width and that far apart past its
/// `gap`, in the layout's pixels, the row centered across the window: those up to its value of
/// `filled`, the rest of `empty`; under the pointer, a row of one box more of `hilite`, each the
/// box and its gap wide, half that left and a third of a box down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SliderBoxes {
    pub filled: PanelIcon,
    pub empty: PanelIcon,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hilite: Option<PanelIcon>,
    pub gap: u16,
}

/// A list box: the look of its selected row in each of the list's states, its columns' widths,
/// each a percent of its rows' width, its rows' start `rows_top` below its top and the pixels
/// between each row's text and the next, `row_gap`, and its scroll bar, none for a list of none,
/// whose column then spans the scroll bar's place; whether its view follows its last row as rows
/// come while it shows it, as a chat's; its own looks draw under its rows, its text's size, margin
/// and shadow its rows' (02-engine-core.md, A list's rows are its screen's).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListBox {
    pub selected: ByState<WindowDraw>,
    pub columns: Vec<u8>,
    pub rows_top: u16,
    pub row_gap: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll_bar: Option<ScrollBar>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follows_end: bool,
}

/// A list's scroll bar down its right edge, `width` wide and `inset` in from its right, top and
/// bottom: its up button at its top and its down button at its bottom, each `button_height`
/// high, and between them, a pixel from each, its track, whose thumb, `thumb_height` high, a drag
/// moves and a click off it pages `page_percent` of the track toward the click; each part draws
/// its image of each state, in the layout's pixels (02-engine-core.md, A list scrolls by a slider).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScrollBar {
    pub width: u16,
    pub inset: u16,
    pub button_height: u16,
    pub thumb_height: u16,
    pub page_percent: u8,
    pub up: ByState<Option<PanelIcon>>,
    pub down: ByState<Option<PanelIcon>>,
    pub thumb: ByState<Option<PanelIcon>>,
}

/// A combo box: its edit box's looks, which show its selected row's first cell, its drop-down
/// button's images at its right, `button_width` wide, and its list, which a click on either opens
/// below it, drawn in its own looks and as high as up to `most_shown` rows; its text's colors are
/// its edit box's (02-engine-core.md, A combo box opens its list below).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComboBox {
    pub edit: ByState<WindowDraw>,
    pub button: ByState<Option<PanelIcon>>,
    pub button_width: u16,
    pub list: ListBox,
    pub list_draws: ByState<WindowDraw>,
    pub most_shown: NonZeroU16,
}

/// An entry field: the most characters it holds, and which characters it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntryField {
    pub most_chars: u16,
    pub chars: EntryChars,
}

/// The characters an entry field takes: any, ASCII's, ASCII's letters and digits, or digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryChars {
    Any,
    Ascii,
    AlphaNumeric,
    Digits,
}

impl WindowKind {
    /// Whether the pointer highlights it: every kind but a plain window.
    pub const fn hovers(&self) -> bool {
        !matches!(self, Self::Plain)
    }

    pub(crate) const fn is_plain(&self) -> bool {
        matches!(self, Self::Plain)
    }
}

impl ListBox {
    /// Whether its columns are some, each wider than none, and fill no more than its rows'
    /// width.
    pub(crate) fn columns_fit(&self) -> bool {
        let total: u32 = self.columns.iter().map(|&width| u32::from(width)).sum();
        !self.columns.is_empty() && self.columns.iter().all(|&width| width > 0) && total <= 100
    }

    /// Whether its scroll bar, if any, pages a share of its track from more than none to all.
    pub(crate) fn pages(&self) -> bool {
        (self.scroll_bar.as_ref()).is_none_or(|bar| (1..=100).contains(&bar.page_percent))
    }
}

impl EntryChars {
    /// Whether it takes `character`.
    pub const fn takes(self, character: char) -> bool {
        match self {
            Self::Any => true,
            Self::Ascii => character.is_ascii(),
            Self::AlphaNumeric => character.is_ascii_alphanumeric(),
            Self::Digits => character.is_ascii_digit(),
        }
    }
}
