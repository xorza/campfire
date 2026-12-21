use std::num::NonZeroU16;

use campfire_client_files::{
    ByState, CheckBox, ComboBox, EntryChars, EntryField, LayoutError, LayoutFile, LayoutWindow,
    ListBox, PanelIcon, PixelRect, RadioButton, ScrollBar, Slider, SliderBoxes, TextAlign,
    TextColor, WindowDraw, WindowKind, WindowText,
};
use campfire_common::DeclaredName;
use campfire_values::TextId;

use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::csf::string_table::StringTable;
use crate::zero_hour::format::ini::mapped_image_ini::MappedImageIni;
use crate::zero_hour::format::wnd::wnd_file::{
    WndColors, WndCombo, WndData, WndDraw, WndDrawn, WndEntry, WndKind, WndList, WndStates,
    WndWindow,
};
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::loss::panel_drop_cause::PanelDropCause;
use crate::zero_hour::loss::window_drop_cause::WindowDropCause;
use crate::zero_hour::rules::archive_layout::ArchiveLayout;
use crate::zero_hour::stages::panel_import::PanelImport;
use crate::zero_hour::types::mode_texts::ModeTexts;
use crate::zero_hour::types::text_pattern::TextPattern;

/// The conversion of the game's window layouts to the client's (09-zero-hour.md, A layout
/// converts what the client draws; 09-zero-hour.md, A label is a text of the package): their
/// images, of the mapped images `images` whose textures `texture` finds, the panel's atlases among
/// them; the text of each label they show, of `strings`, by its id, for the mode's text; and what
/// it drops, written to `losses`.
#[derive(Debug)]
pub(crate) struct LayoutImport<'a, F> {
    pub(crate) images: &'a MappedImageIni,
    pub(crate) texture: F,
    pub(crate) strings: &'a StringTable,
    pub(crate) panel: &'a mut PanelImport,
    pub(crate) losses: &'a mut LossLog,
    pub(crate) texts: ModeTexts,
}

/// The left margin of a static text not centered, `TextData::leftMargin`'s 7 pixels.
const LEFT_MARGIN: u16 = 7;

/// How far a text's border falls as its shadow, right and down, as `W3DDisplayString::draw`
/// draws its drop color a pixel off.
const SHADOW_OFFSET: [i16; 2] = [1, 1];

/// The places of a push button's left end, middle and right end among a state's draw data,
/// `GadgetButtonGetLeftEnabledImage` and its kin's 0, 5 and 6.
const BAR: [usize; 3] = [0, 5, 6];

/// The places of a radio button's left end, middle and right end among a state's draw data,
/// `GadgetRadioGetEnabledImage` and its kin's 0, 1 and 2; a checked one's among the highlight's,
/// `GadgetRadioGetSelectedImage` and its kin's 3, 4 and 5.
const RADIO_BAR: [usize; 3] = [0, 1, 2];
const RADIO_CHECKED_BAR: [usize; 3] = [3, 4, 5];

/// The places of an entry field's left end, middle and right end among a state's draw data,
/// `GadgetTextEntryGetEnabledImageLeft` and its kin's 0, 2 and 1.
const ENTRY_BAR: [usize; 3] = [0, 2, 1];

/// The places of a check box's box unchecked and checked among a state's draw data,
/// `GadgetCheckBoxGetEnabledUncheckedBoxImage` and its kin's 1 and 2.
const CHECK_BOXES: [usize; 2] = [1, 2];

/// How far a check box's box stands in from its window's top and bottom, as
/// `W3DGadgetCheckBoxImageDraw` draws it 3 pixels down and 6 short of its height.
const CHECK_INSET: u16 = 3;

/// The gap between a slider's boxes, `W3DGadgetHorizontalSliderImageDraw`'s 2 pixels.
const SLIDER_GAP: u16 = 2;

/// How far an entry field's text stands in from its left, `W3DGadgetTextEntryImageDraw`'s 5
/// pixels.
const ENTRY_MARGIN: u16 = 5;

/// A slider's thumb, `HORIZONTAL_SLIDER_THUMB_WIDTH` by `HORIZONTAL_SLIDER_THUMB_HEIGHT` pixels.
const SLIDER_THUMB: [u16; 2] = [13, 16];

/// The share of a slider's or a scroll bar's track a click off its thumb moves it toward the
/// click, as `GadgetHorizontalSliderInput` and `GadgetVerticalSliderInput` move it a fifth of
/// the track.
const PAGE_PERCENT: u8 = 20;

/// The places of a list's selected row's left end, middle and right end among a state's draw
/// data, `GadgetListBoxGetEnabledSelectedItemImageLeft` and its kin's 1, 3 and 2; and of its small
/// middle, 4, without which `drawListBoxText` draws no selected row.
const SELECTED_BAR: [usize; 3] = [1, 3, 2];
const SELECTED_SMALL_MIDDLE: usize = 4;

/// How far a list's rows stand below its top, as `W3DGadgetListBoxImageDraw` draws them 4 pixels
/// down; and the pixels between a row's text and the next, as `drawListBoxText` steps a row its
/// text's height and 1.
const ROWS_TOP: u16 = 4;
const ROW_GAP: u16 = 1;

/// How far a list's rows' text stands in from each column's left, `TEXT_X_OFFSET`'s 5 pixels.
const ROW_MARGIN: u16 = 5;

/// A list's scroll bar as `GadgetListboxCreateScrollbar` makes it: 21 pixels wide, 2 in from the
/// list's right, top and bottom, its buttons 22 high, and its thumb, which `gogoGadgetSlider`
/// makes a pixel higher than its track is wide.
const SCROLL_WIDTH: u16 = 21;
const SCROLL_INSET: u16 = 2;
const SCROLL_BUTTON_HEIGHT: u16 = 22;

/// A combo box's drop-down button's width, `gogoGadgetComboBox`'s 21 pixels.
const DROP_DOWN_WIDTH: u16 = 21;

impl<F: Fn(&str) -> Option<ArchivePath>> LayoutImport<'_, F> {
    /// The layout of `layout`: each window the client draws, its children after it; a window of
    /// a kind the client holds none of, or of no rectangle, dropped with its children.
    pub(crate) fn layout(&mut self, layout: &ArchiveLayout) -> Result<LayoutFile, ZeroHourError> {
        let file = &layout.file;
        let size = |pixels: i32| u16::try_from(pixels).ok().and_then(NonZeroU16::new);
        let (Some(width), Some(height)) = (size(file.size[0]), size(file.size[1])) else {
            return Err(ZeroHourError::LayoutSize(layout.path.clone()));
        };
        // The place among the converted of each window of the file; none for one dropped.
        let mut places: Vec<Option<u16>> = Vec::with_capacity(file.windows.len());
        let mut windows = Vec::with_capacity(file.windows.len());
        let refused = |error| ZeroHourError::Layout {
            path: layout.path.clone(),
            error,
        };
        for window in &file.windows {
            let parent = match window.parent.map(|at| places[at]) {
                Some(None) => {
                    places.push(None);
                    continue;
                }
                Some(Some(parent)) => Some(parent),
                None => None,
            };
            let Some(converted) = self.window(window, parent)? else {
                places.push(None);
                continue;
            };
            let place = u16::try_from(windows.len())
                .map_err(|_| refused(LayoutError::TooMany(windows.len() + 1)))?;
            windows.push(converted);
            places.push(Some(place));
        }
        LayoutFile::new([width, height], windows).map_err(refused)
    }

    /// The window of `window`, under the converted window `parent`; none, written to the losses,
    /// for a kind the client holds none of or no rectangle.
    fn window(
        &mut self,
        window: &WndWindow,
        parent: Option<u16>,
    ) -> Result<Option<LayoutWindow>, ZeroHourError> {
        let kind = match window.kind {
            WndKind::User | WndKind::StaticText => WindowKind::Plain,
            WndKind::PushButton => WindowKind::Button,
            WndKind::CheckBox | WndKind::RadioButton | WndKind::HorzSlider
                if !window.status.image =>
            {
                self.drop(window, WindowDropCause::Colors);
                return Ok(None);
            }
            WndKind::CheckBox
            | WndKind::RadioButton
            | WndKind::HorzSlider
            | WndKind::EntryField => {
                let Some(kind) = self.widget(window)? else {
                    return Ok(None);
                };
                kind
            }
            WndKind::ComboBox if !window.status.image => {
                self.drop(window, WindowDropCause::Colors);
                return Ok(None);
            }
            WndKind::ScrollListBox | WndKind::ComboBox if window.label.is_some() => {
                self.drop(window, WindowDropCause::Data);
                return Ok(None);
            }
            WndKind::ScrollListBox | WndKind::ComboBox => {
                let Some(kind) = self.list(window)? else {
                    return Ok(None);
                };
                kind
            }
            WndKind::VertSlider | WndKind::ProgressBar | WndKind::TabControl => {
                self.drop(window, WindowDropCause::Kind);
                return Ok(None);
            }
        };
        let edge = |edge: i32| u16::try_from(edge).ok();
        let [left, top, right, bottom] = window.rect.map(edge);
        let rect = match (left, top, right, bottom) {
            (Some(left), Some(top), Some(right), Some(bottom)) => {
                PixelRect::new(left, top, right, bottom)
            }
            _ => None,
        };
        let Some(rect) = rect else {
            self.drop(window, WindowDropCause::Rect);
            return Ok(None);
        };
        let name = self.name(window);
        let text = self.text(window);
        if text.is_none() && matches!(kind, WindowKind::ListBox(_) | WindowKind::ComboBox(_)) {
            return Ok(None);
        }
        Ok(Some(LayoutWindow {
            name,
            parent,
            rect,
            kind,
            draws: self.draws(window)?,
            text,
            hidden: window.status.hidden,
            disabled: !window.status.enabled,
            passes: window.status.no_input,
        }))
    }

    /// The kind of the widget `window`, drawn in images, with its data and its looks past its
    /// window's own; none, written to the losses, for a widget of no data of its kind or of data
    /// past what its kind holds, and for a slider of no boxes' images.
    fn widget(&mut self, window: &WndWindow) -> Result<Option<WindowKind>, ZeroHourError> {
        let kind = match (window.kind, window.data.clone()) {
            (WndKind::CheckBox, _) => {
                let [unchecked, checked] = CHECK_BOXES;
                WindowKind::CheckBox(Box::new(CheckBox {
                    unchecked: self.images(window, unchecked)?,
                    checked: self.images(window, checked)?,
                    inset: CHECK_INSET,
                }))
            }
            (WndKind::RadioButton, Some(WndData::Radio { group })) => {
                let Ok(group) = u16::try_from(group) else {
                    self.drop(window, WindowDropCause::Data);
                    return Ok(None);
                };
                let checked = self.bar(window, &window.draws.hilite, RADIO_CHECKED_BAR)?;
                WindowKind::RadioButton(Box::new(RadioButton { group, checked }))
            }
            (WndKind::HorzSlider, Some(WndData::Slider { least, most })) if least < most => {
                let WndStates {
                    enabled: _,
                    disabled: boxes,
                    hilite,
                } = &window.draws;
                let (Some(filled), Some(empty)) = (Self::named(boxes, 0), Self::named(boxes, 1))
                else {
                    self.drop(window, WindowDropCause::NoImage);
                    return Ok(None);
                };
                let (Some(filled), Some(empty)) =
                    (self.image(window, filled)?, self.image(window, empty)?)
                else {
                    return Ok(None);
                };
                let hilite = match Self::named(hilite, 0) {
                    Some(image) => self.image(window, image)?,
                    None => None,
                };
                let [thumb_width, thumb_height] = SLIDER_THUMB.map(|edge| {
                    NonZeroU16::new(edge).expect("the original's thumb is wider than nothing")
                });
                WindowKind::Slider(Box::new(Slider {
                    least,
                    most,
                    thumb: [thumb_width, thumb_height],
                    page_percent: PAGE_PERCENT,
                    boxes: SliderBoxes {
                        filled,
                        empty,
                        hilite,
                        gap: SLIDER_GAP,
                    },
                }))
            }
            (WndKind::EntryField, Some(WndData::Entry(entry))) => {
                let Some(field) = self.entry(window, entry) else {
                    self.drop(window, WindowDropCause::Data);
                    return Ok(None);
                };
                WindowKind::EntryField(field)
            }
            _ => {
                self.drop(window, WindowDropCause::Data);
                return Ok(None);
            }
        };
        Ok(Some(kind))
    }

    /// The kind of the list box or combo box `window`, whose parts draw in images; none, written
    /// to the losses, for one of no data of its kind, or of data past what its kind holds: several
    /// rows taken, an edit box that takes text, columns of no width or past its own, a track that
    /// draws an image, or no row shown (12-client.md, A list's rows are its screen's).
    fn list(&mut self, window: &WndWindow) -> Result<Option<WindowKind>, ZeroHourError> {
        let parts = &window.parts;
        let track_drawn = [
            &parts.track.enabled,
            &parts.track.disabled,
            &parts.track.hilite,
        ]
        .iter()
        .any(|draws| draws.iter().any(|draw| draw.image.is_some()));
        let rows = |columns: Vec<u8>, scroll_bar: Option<ScrollBar>| ListBox {
            selected: ByState::default(),
            columns,
            rows_top: ROWS_TOP,
            row_gap: ROW_GAP,
            scroll_bar,
            follows_end: false,
        };
        let kind = match (window.kind, &window.data) {
            (WndKind::ScrollListBox, Some(WndData::List(list)))
                if !list.multi_select && (!list.scroll_bar || !track_drawn) =>
            {
                let Some(columns) = Self::columns(list) else {
                    self.drop(window, WindowDropCause::Data);
                    return Ok(None);
                };
                let scroll_bar = if list.scroll_bar {
                    Some(self.scroll_bar(window)?)
                } else {
                    None
                };
                WindowKind::ListBox(Box::new(ListBox {
                    selected: self.selected(window, &window.draws)?,
                    follows_end: list.scroll_if_at_end,
                    ..rows(columns, scroll_bar)
                }))
            }
            (WndKind::ComboBox, Some(WndData::Combo(combo))) if !combo.editable && !track_drawn => {
                let WndCombo { most_shown, .. } = *combo;
                let Some(most_shown) = u16::try_from(most_shown).ok().and_then(NonZeroU16::new)
                else {
                    self.drop(window, WindowDropCause::Data);
                    return Ok(None);
                };
                let mut edit = ByState::default();
                for (draws, edit) in Self::states(&parts.edit_box, &mut edit) {
                    *edit = self.bar(window, draws, ENTRY_BAR)?;
                }
                let scroll_bar = self.scroll_bar(window)?;
                WindowKind::ComboBox(Box::new(ComboBox {
                    edit,
                    button: self.icons(window, &parts.drop_down)?,
                    button_width: DROP_DOWN_WIDTH,
                    list: ListBox {
                        selected: self.selected(window, &parts.list)?,
                        ..rows(vec![100], Some(scroll_bar))
                    },
                    list_draws: drawn(self.icons(window, &parts.list)?),
                    most_shown,
                }))
            }
            _ => {
                self.drop(window, WindowDropCause::Data);
                return Ok(None);
            }
        };
        Ok(Some(kind))
    }

    /// The widths of `list`'s columns, in percent of its rows' width, all of one of a single
    /// column; none for a column of no width or columns past the rows' width.
    fn columns(list: &WndList) -> Option<Vec<u8>> {
        if list.column_percents.is_empty() {
            return Some(vec![100]);
        }
        let columns: Vec<u8> = (list.column_percents.iter())
            .map(|&width| u8::try_from(width).ok().filter(|&width| width > 0))
            .collect::<Option<_>>()?;
        let total: u32 = columns.iter().map(|&width| u32::from(width)).sum();
        (total <= 100).then_some(columns)
    }

    /// The scroll bar of the list `window`, its buttons' and its thumb's images.
    fn scroll_bar(&mut self, window: &WndWindow) -> Result<ScrollBar, ZeroHourError> {
        let parts = &window.parts;
        Ok(ScrollBar {
            width: SCROLL_WIDTH,
            inset: SCROLL_INSET,
            button_height: SCROLL_BUTTON_HEIGHT,
            thumb_height: SCROLL_WIDTH + 1,
            page_percent: PAGE_PERCENT,
            up: self.icons(window, &parts.up)?,
            down: self.icons(window, &parts.down)?,
            thumb: self.icons(window, &parts.thumb)?,
        })
    }

    /// The look of a list's selected row in each state of the list's draw data `states`: a bar
    /// of its three images, nothing for a state that names no small middle.
    fn selected(
        &mut self,
        window: &WndWindow,
        states: &WndStates<Vec<WndDraw>>,
    ) -> Result<ByState<WindowDraw>, ZeroHourError> {
        let mut selected = ByState::default();
        for (draws, look) in Self::states(states, &mut selected) {
            if Self::named(draws, SELECTED_SMALL_MIDDLE).is_some() {
                *look = self.bar(window, draws, SELECTED_BAR)?;
            }
        }
        Ok(selected)
    }

    /// The first image of each state of the draw data `states` of a part of `window`, none for a
    /// state that names none.
    fn icons(
        &mut self,
        window: &WndWindow,
        states: &WndStates<Vec<WndDraw>>,
    ) -> Result<ByState<Option<PanelIcon>>, ZeroHourError> {
        let mut icons = ByState::default();
        for (draws, icon) in Self::states(states, &mut icons) {
            if let Some(name) = Self::named(draws, 0) {
                *icon = self.image(window, name)?;
            }
        }
        Ok(icons)
    }

    /// Each state's draw data of `states` beside its place in `into`.
    fn states<'s, 'i, T>(
        states: &'s WndStates<Vec<WndDraw>>,
        into: &'i mut ByState<T>,
    ) -> [(&'s [WndDraw], &'i mut T); 3] {
        [
            (&states.enabled, &mut into.enabled),
            (&states.disabled, &mut into.disabled),
            (&states.hilite, &mut into.hilite),
        ]
    }

    /// The entry field of `entry`'s data, the first of its digits, its letters and digits and its
    /// ASCII alone it takes, as `GadgetTextEntryInput` checks them in that order; none for no
    /// character or more than a `u16` counts. Its hiding of its text is written to the losses.
    fn entry(&mut self, window: &WndWindow, entry: WndEntry) -> Option<EntryField> {
        let most_chars = u16::try_from(entry.most_chars)
            .ok()
            .filter(|&most| most > 0)?;
        if entry.secret {
            self.drop(window, WindowDropCause::Secret);
        }
        let chars = if entry.digits {
            EntryChars::Digits
        } else if entry.alpha_numeric {
            EntryChars::AlphaNumeric
        } else if entry.ascii {
            EntryChars::Ascii
        } else {
            EntryChars::Any
        };
        Some(EntryField { most_chars, chars })
    }

    /// The name of the image at `place` of the draw data `draws`; none for an entry of none.
    fn named(draws: &[WndDraw], place: usize) -> Option<&str> {
        draws.get(place)?.image.as_deref()
    }

    /// The image at `place` of each state's draw data of `window`, none for a state that names
    /// none.
    fn images(
        &mut self,
        window: &WndWindow,
        place: usize,
    ) -> Result<ByState<WindowDraw>, ZeroHourError> {
        let mut draw = |name: Option<&str>| -> Result<WindowDraw, ZeroHourError> {
            Ok(match name {
                Some(name) => {
                    (self.image(window, name)?).map_or(WindowDraw::None, WindowDraw::Image)
                }
                None => WindowDraw::None,
            })
        };
        let names = window.images(place);
        Ok(ByState {
            enabled: draw(names.enabled)?,
            disabled: draw(names.disabled)?,
            hilite: draw(names.hilite)?,
        })
    }

    /// The window's own name as `window_name` gives it; none for a window of no name, or,
    /// written to the losses, of one no declared name spells.
    fn name(&mut self, window: &WndWindow) -> Option<DeclaredName> {
        let own = window.own_name();
        if own.is_empty() {
            return None;
        }
        let name = window_name(own);
        if name.is_none() {
            self.drop(window, WindowDropCause::Name);
        }
        name
    }

    /// What the window draws in each state, as `W3DGameWinDefaultDraw` and the gadgets' draws
    /// draw it: nothing of one see-through or of `W3DNoDraw`, nor of a check box or a slider, whose kind draws its
    /// looks; a bar of three images of a state, a push button's when its enabled state names a
    /// middle one, a radio button's and an entry field's of the `IMAGE` status; else its state's
    /// first image, of the `IMAGE` status; else its first color and border, as
    /// `W3DGadgetTextEntryDraw` fills an entry field of no images, nothing when neither has
    /// alpha. A state
    /// that names no image draws nothing, as the game's does.
    fn draws(&mut self, window: &WndWindow) -> Result<ByState<WindowDraw>, ZeroHourError> {
        let bar = match window.kind {
            _ if window.status.see_through || window.drawn == WndDrawn::Nothing => {
                return Ok(ByState::default());
            }
            WndKind::CheckBox | WndKind::HorzSlider => return Ok(ByState::default()),
            WndKind::PushButton
                if window.status.image && window.images(BAR[1]).enabled.is_some() =>
            {
                Some(BAR)
            }
            WndKind::RadioButton => Some(RADIO_BAR),
            WndKind::EntryField if window.status.image => Some(ENTRY_BAR),
            _ => None,
        };
        let mut draw = |draws: &[WndDraw]| -> Result<WindowDraw, ZeroHourError> {
            if let Some(places) = bar {
                return self.bar(window, draws, places);
            }
            if window.status.image {
                let Some(image) = Self::named(draws, 0) else {
                    return Ok(WindowDraw::None);
                };
                return Ok(self
                    .image(window, image)?
                    .map_or(WindowDraw::None, WindowDraw::Image));
            }
            let Some(first) = draws.first() else {
                return Ok(WindowDraw::None);
            };
            let WndColors { color, border } = first.colors;
            Ok(if color[3] == 0 && border[3] == 0 {
                WindowDraw::None
            } else {
                WindowDraw::Fill { color, border }
            })
        };
        Ok(ByState {
            enabled: draw(&window.draws.enabled)?,
            disabled: draw(&window.draws.disabled)?,
            hilite: draw(&window.draws.hilite)?,
        })
    }

    /// The bar of a state's draw data `draws`, its left end, its middle and its right end at
    /// `places`; nothing when it names no image at one of them, as `drawButtonImage` returns
    /// without its three, or when one does not convert.
    fn bar(
        &mut self,
        window: &WndWindow,
        draws: &[WndDraw],
        places: [usize; 3],
    ) -> Result<WindowDraw, ZeroHourError> {
        let [left, middle, right] = places.map(|place| Self::named(draws, place));
        let (Some(left), Some(middle), Some(right)) = (left, middle, right) else {
            return Ok(WindowDraw::None);
        };
        let left = self.image(window, left)?;
        let middle = self.image(window, middle)?;
        let right = self.image(window, right)?;
        Ok(match (left, middle, right) {
            (Some(left), Some(middle), Some(right)) => WindowDraw::Bar {
                left,
                middle,
                right,
            },
            _ => WindowDraw::None,
        })
    }

    /// The image `name` of a window's state, its texture among those the panel writes; none,
    /// written to the losses, for one the client does not draw.
    fn image(
        &mut self,
        window: &WndWindow,
        name: &str,
    ) -> Result<Option<PanelIcon>, ZeroHourError> {
        match PanelImport::found(self.images, &self.texture, Some(name)) {
            Ok(found) => self.panel.image(found).map(Some),
            Err(miss) => {
                self.drop(window, WindowDropCause::from(miss));
                Ok(None)
            }
        }
    }

    /// The text of a push button or a radio button, at its center; of a static text, at its
    /// center or past the left margin; of a check box, past its box, the window's height from its
    /// left, as `drawCheckBoxText` draws it; of an entry field or a combo box's edit box, past its
    /// margin; of a list's rows, past their columns' margin; each at its middle
    /// from top to bottom, at its font's size in pixels at 96 dots an inch, as `FontCharsClass`
    /// makes it, an entry field's of no text (12-client.md, An entry field starts empty); none
    /// for another kind, or, written to the losses, for a font of no size.
    fn text(&mut self, window: &WndWindow) -> Option<WindowText> {
        let align = match window.kind {
            WndKind::PushButton | WndKind::RadioButton => TextAlign::Centered,
            WndKind::StaticText if window.centered => TextAlign::Centered,
            WndKind::StaticText => TextAlign::Left(LEFT_MARGIN),
            WndKind::CheckBox => {
                let [_, top, _, bottom] = window.rect;
                TextAlign::Left(
                    u16::try_from(bottom - top).expect("a converted window's height fits a u16"),
                )
            }
            WndKind::EntryField | WndKind::ComboBox => TextAlign::Left(ENTRY_MARGIN),
            WndKind::ScrollListBox => TextAlign::Left(ROW_MARGIN),
            _ => return None,
        };
        if window.font_size <= 0 {
            self.drop(window, WindowDropCause::Font);
            return None;
        }
        // An entry field's label is its starting text itself, not a string's, as
        // `setWindowText` translates it; the client starts it empty.
        let id = (window.label.as_deref())
            .filter(|_| window.kind != WndKind::EntryField)
            .and_then(|label| self.label(window, label));
        let colors = |colors: WndColors| TextColor {
            color: colors.color,
            shadow: colors.border,
        };
        Some(WindowText {
            id,
            size: window.font_size as f32 * 96.0 / 72.0,
            align,
            shadow_offset: SHADOW_OFFSET,
            colors: ByState {
                enabled: colors(window.text_colors.enabled),
                disabled: colors(window.text_colors.disabled),
                hilite: colors(window.text_colors.hilite),
            },
        })
    }

    /// The id of the text of `label`, `label-` and the label in lower case, its colon a hyphen,
    /// its text among the layouts'; none, written to the losses, for a label the string table
    /// lacks, which the game shows as missing, or of a character no id holds.
    fn label(&mut self, window: &WndWindow, label: &str) -> Option<TextId> {
        let text = self.strings.get(label);
        let spelled = (label.bytes())
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b':')
            .then(|| format!("label-{}", label.to_ascii_lowercase().replace(':', "-")));
        let (Some(text), Some(id)) = (text, spelled.as_deref().and_then(TextId::new)) else {
            self.drop(window, WindowDropCause::Label);
            return None;
        };
        self.texts.insert(id.clone(), text.into());
        Some(id)
    }

    /// `id`, its text among the layouts' the string of `label`, a row's of a list, or, of none,
    /// the label past its colon.
    pub(crate) fn row_text(&mut self, id: TextId, label: &str) -> TextId {
        let own = || label.split_once(':').map_or(label, |(_, own)| own);
        let text = self.strings.get(label).unwrap_or_else(own);
        self.texts.insert(id.clone(), text.into());
        id
    }

    /// `id`, its text among the layouts' the string of `label`, a format string whose
    /// conversions are `arguments` (09-zero-hour.md, A format string is a text's arguments); of
    /// a label the table lacks, or a string of other conversions, `arguments` alone, written to
    /// the losses.
    pub(crate) fn printf_text(
        &mut self,
        id: TextId,
        label: &str,
        arguments: &[DeclaredName],
    ) -> TextId {
        let pattern = (self.strings.get(label))
            .and_then(|text| TextPattern::printf(text, arguments))
            .unwrap_or_else(|| {
                (self.losses).drop(Dropped::of(label, PanelDropCause::LineText));
                TextPattern::arguments(arguments)
            });
        self.texts.insert(id.clone(), pattern);
        id
    }

    fn drop(&mut self, window: &WndWindow, cause: WindowDropCause) {
        self.losses.drop(Dropped::of(&window.name, cause));
    }
}

/// The name of a window of the own name `own`, in snake case, as `ButtonOk` is `button_ok`;
/// none for one no declared name spells.
pub(crate) fn window_name(own: &str) -> Option<DeclaredName> {
    DeclaredName::new(&snake_case(own))
}

/// `name` in snake case: an underscore before each capital that follows a lowercase letter or a
/// digit, every letter in lower case, and an underscore for each character but a letter or a
/// digit.
fn snake_case(name: &str) -> String {
    let mut snake = String::with_capacity(name.len() + name.len() / 2);
    let mut after_lower = false;
    for char in name.chars() {
        if char.is_ascii_uppercase() && after_lower {
            snake.push('_');
        }
        after_lower = char.is_ascii_lowercase() || char.is_ascii_digit();
        snake.push(if char.is_ascii_alphanumeric() {
            char.to_ascii_lowercase()
        } else {
            '_'
        });
    }
    snake
}

/// Each of `icons` drawn over its whole window, nothing for none.
fn drawn(icons: ByState<Option<PanelIcon>>) -> ByState<WindowDraw> {
    let draw = |icon: Option<PanelIcon>| icon.map_or(WindowDraw::None, WindowDraw::Image);
    ByState {
        enabled: draw(icons.enabled),
        disabled: draw(icons.disabled),
        hilite: draw(icons.hilite),
    }
}

#[cfg(test)]
pub(crate) mod samples {
    use crate::zero_hour::types::mode_texts::ModeTexts;

    use campfire_client_files::{PanelIcon, PixelRect};
    use campfire_values::PackagePath;

    use crate::zero_hour::archive_path::ArchivePath;
    use crate::zero_hour::format::csf::string_table::StringTable;
    use crate::zero_hour::format::csf::string_table::samples::strings;
    use crate::zero_hour::format::ini::mapped_image_ini::MappedImageIni;
    use crate::zero_hour::format::wnd::wnd_file::samples::IMAGES;
    use crate::zero_hour::loss::import_loss::ImportLoss;
    use crate::zero_hour::loss::loss_log::LossLog;
    use crate::zero_hour::loss::window_drop_cause::WindowDropCause;
    use crate::zero_hour::stages::layout_import::LayoutImport;
    use crate::zero_hour::stages::panel_import::PanelImport;

    /// The fixture's images and string table, which a test's layouts draw and show.
    pub(crate) struct Sources {
        pub(crate) images: MappedImageIni,
        pub(crate) strings: StringTable,
    }

    impl Sources {
        pub(crate) fn new() -> Self {
            let mut images = MappedImageIni::default();
            images.read(IMAGES.as_bytes()).unwrap();
            Self {
                images,
                strings: StringTable::read(&strings()).unwrap(),
            }
        }

        /// The import of layouts of these sources into `panel` and `losses`, the sign's texture the
        /// one an archive holds.
        pub(crate) fn import<'a>(
            &'a self,
            panel: &'a mut PanelImport,
            losses: &'a mut LossLog,
        ) -> LayoutImport<'a, impl Fn(&str) -> Option<ArchivePath>> {
            LayoutImport {
                images: &self.images,
                texture: |name: &str| {
                    (name.eq_ignore_ascii_case("sign.tga"))
                        .then(|| ArchivePath::of("art\\textures\\sign.tga"))
                },
                strings: &self.strings,
                panel,
                losses,
                texts: ModeTexts::default(),
            }
        }
    }

    /// The sign's rectangle from `left` to `right` and `top` to `bottom`, as a window draws it.
    pub(crate) fn sign(left: u16, top: u16, right: u16, bottom: u16) -> PanelIcon {
        PanelIcon {
            texture: PackagePath::parse("client/textures/art/textures/sign.ktx2").unwrap(),
            rect: PixelRect::new(left, top, right, bottom).unwrap(),
        }
    }

    /// The window and the causes `losses` holds, which a layout writes no other loss to.
    pub(crate) fn causes(losses: LossLog) -> Vec<(String, WindowDropCause)> {
        let window = |loss| match loss {
            ImportLoss::Window(dropped) => (dropped.name, dropped.cause),
            other => panic!("a layout drops windows alone, not {other:?}"),
        };
        losses.finish().into_iter().map(window).collect()
    }
}

#[cfg(test)]
mod tests;
