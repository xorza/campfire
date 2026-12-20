use crate::zero_hour::format::latin_1;
use crate::zero_hour::format::wnd::error::WndError;

/// A window layout of the game, a `.wnd` file, as `GameWindowManager::winCreateFromScript` reads
/// it: its windows, each after its parent, each of what the import reads; and the resolution, in
/// pixels, the layout was made at, which every window's rectangle is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WndFile {
    pub(crate) size: [i32; 2],
    pub(crate) windows: Vec<WndWindow>,
}

/// A window of a layout: its parent's place, none for a root; its kind; its whole name, the file's
/// name, a colon, then its own; its rectangle, its left, top, right and bottom; its status; its
/// font's size in points; its text's label; its text's colors; the draw data of each state;
/// whether its static text is centered across it, `STATICTEXTDATA`'s `CENTERED`; its gadget's
/// data, none for a window of none; and the draw data of its gadget's parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WndWindow {
    pub(crate) parent: Option<usize>,
    pub(crate) kind: WndKind,
    pub(crate) name: String,
    pub(crate) rect: [i32; 4],
    pub(crate) status: WndStatus,
    pub(crate) font_size: i32,
    pub(crate) label: Option<String>,
    pub(crate) text_colors: WndStates<WndColors>,
    pub(crate) draws: WndStates<Vec<WndDraw>>,
    pub(crate) centered: bool,
    pub(crate) data: Option<WndData>,
    pub(crate) parts: WndParts,
    pub(crate) drawn: WndDrawn,
    /// The resolution it was made at, its width and height in pixels.
    creation: [i32; 2],
    /// The line of its `WINDOW`, from 1; 0 for a window the import adds.
    line: usize,
}

/// Whether a window draws, by its `DRAWCALLBACK`: by its kind's draw, or not at all, as
/// `W3DNoDraw` draws nothing, which the control bar's windows take where its scheme draws.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum WndDrawn {
    #[default]
    Drawn,
    Nothing,
}

/// A window's `WINDOWTYPE`, each kind the game makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WndKind {
    User,
    PushButton,
    StaticText,
    CheckBox,
    RadioButton,
    ScrollListBox,
    EntryField,
    ComboBox,
    HorzSlider,
    VertSlider,
    ProgressBar,
    TabControl,
}

/// A gadget's data, as `GameWindowManagerScript.cpp` reads it: a radio button's
/// `RADIOBUTTONDATA`, its group; a slider's `SLIDERDATA`, its least and its most value; an entry
/// field's `TEXTENTRYDATA`; a list box's `LISTBOXDATA`; or a combo box's `COMBOBOXDATA`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WndData {
    Radio { group: i32 },
    Slider { least: i32, most: i32 },
    Entry(WndEntry),
    List(WndList),
    Combo(WndCombo),
}

/// A list box's data: whether it has a scroll bar, `SCROLLBAR`, takes several rows,
/// `MULTISELECT`, and follows its last row as one comes while it shows it, `SCROLLIFATEND`, which
/// a file may leave out for no, and its columns' widths in percent of its rows' width,
/// `COLUMNSWIDTH`, one of each of its `COLUMNS`, none for a list of one column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WndList {
    pub(crate) scroll_bar: bool,
    pub(crate) multi_select: bool,
    pub(crate) scroll_if_at_end: bool,
    pub(crate) column_percents: Vec<i32>,
}

/// A combo box's data: whether its edit box takes text, `ISEDITABLE`, and the most rows its list
/// shows, `MAXDISPLAY`; the rest of its fields, what its edit box takes, the import reads no
/// further, as no combo box of the game's menus takes text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WndCombo {
    pub(crate) editable: bool,
    pub(crate) most_shown: i32,
}

/// The draw data of a gadget's parts, as `GameWindowManagerScript.cpp` gives each to the window
/// it makes: a list's scroll bar's up button, `LISTBOX*UPBUTTONDRAWDATA`, its down button,
/// `LISTBOX*DOWNBUTTONDRAWDATA`, its track, `LISTBOX*SLIDERDRAWDATA`, and its thumb,
/// `SLIDERTHUMB*DRAWDATA`; and a combo box's drop-down button, `COMBOBOXDROPDOWNBUTTON*DRAWDATA`,
/// its edit box, `COMBOBOXEDITBOX*DRAWDATA`, and its list, `COMBOBOXLISTBOX*DRAWDATA`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct WndParts {
    pub(crate) up: WndStates<Vec<WndDraw>>,
    pub(crate) down: WndStates<Vec<WndDraw>>,
    pub(crate) track: WndStates<Vec<WndDraw>>,
    pub(crate) thumb: WndStates<Vec<WndDraw>>,
    pub(crate) drop_down: WndStates<Vec<WndDraw>>,
    pub(crate) edit_box: WndStates<Vec<WndDraw>>,
    pub(crate) list: WndStates<Vec<WndDraw>>,
}

/// An entry field's data: the most characters it holds, `MAXLEN`, and whether it hides its text,
/// takes digits alone, letters and digits alone, or ASCII alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WndEntry {
    pub(crate) most_chars: i32,
    pub(crate) secret: bool,
    pub(crate) digits: bool,
    pub(crate) alpha_numeric: bool,
    pub(crate) ascii: bool,
}

/// The `STATUS` flags the import reads: `ENABLED`, `IMAGE`, which draws images in place of
/// colors, `HIDDEN`, `SEE_THRU`, which draws nothing of the window but its children, and
/// `NOINPUT`, which takes no input.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct WndStatus {
    pub(crate) enabled: bool,
    pub(crate) image: bool,
    pub(crate) hidden: bool,
    pub(crate) see_through: bool,
    pub(crate) no_input: bool,
}

/// One of each state of a window: enabled, disabled and highlighted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct WndStates<T> {
    pub(crate) enabled: T,
    pub(crate) disabled: T,
    pub(crate) hilite: T,
}

/// A text's color and its border's, which the game draws as its shadow, in RGB with their alpha.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct WndColors {
    pub(crate) color: [u8; 4],
    pub(crate) border: [u8; 4],
}

/// An entry of a state's draw data: its image's name, none for `NoImage`, and its color and its
/// border's, in RGB with their alpha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WndDraw {
    pub(crate) image: Option<String>,
    pub(crate) colors: WndColors,
}

/// What a line of the file is: a keyword of its blocks, or a field's start.
enum Line<'t> {
    Window,
    End,
    /// `CHILD` and `ENDALLCHILDREN`, which a window's place in the file already gives.
    Children,
    LayoutStart,
    LayoutEnd,
    Field(&'t str),
}

/// The separators of a field's values, as `parseDrawData` and its kin tokenize them.
const SEPARATORS: [char; 7] = [' ', ':', ',', '\n', '\r', '\t', ';'];

/// The most entries a state's draw data holds, `MAX_DRAW_DATA`.
const MOST_DRAWS: usize = 9;

impl WndFile {
    /// The layout of `bytes`, Latin-1 text: its fields, each from its key, `=`, to the `;` that
    /// ends a line; its windows, each from a `WINDOW` to its `END`, those between a window's
    /// own its children; and its layout block, which the import does not read.
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, WndError> {
        let text = latin_1::text(bytes);
        let mut windows: Vec<WndWindow> = Vec::new();
        let mut open: Vec<usize> = Vec::new();
        let mut in_layout = false;
        let mut lines = text.lines().enumerate().map(|(at, line)| (at + 1, line));
        while let Some((line, content)) = lines.next() {
            let trimmed = content.trim();
            if trimmed.is_empty() {
                continue;
            }
            match Self::line(trimmed) {
                Line::LayoutStart => in_layout = true,
                Line::LayoutEnd => in_layout = false,
                _ if in_layout => {}
                Line::Children => {}
                Line::Window => {
                    open.push(windows.len());
                    windows.push(WndWindow::new(open.iter().rev().nth(1).copied(), line));
                }
                Line::End => {
                    open.pop().ok_or(WndError::StrayEnd { line })?;
                }
                Line::Field(key) => {
                    let mut value = trimmed[key.len()..].trim_start().trim_start_matches('=');
                    let mut joined = String::new();
                    while !value.trim_end().ends_with(';') {
                        joined.push_str(value);
                        joined.push('\n');
                        value = lines.next().ok_or(WndError::Unclosed)?.1;
                    }
                    joined.push_str(value);
                    if let Some(&at) = open.last() {
                        windows[at].field(key, &joined, line)?;
                    }
                }
            }
        }
        if !open.is_empty() {
            return Err(WndError::Unclosed);
        }
        let first = windows.first().ok_or(WndError::NoWindow)?;
        let size = first.creation;
        if let Some(other) = windows.iter().find(|window| window.creation != size) {
            return Err(WndError::Resolution { line: other.line });
        }
        Ok(Self { size, windows })
    }

    /// The window of the whole name `name`, of any case, as `NameKeyGenerator` keys a name.
    pub(crate) fn window_mut(&mut self, name: &str) -> Option<&mut WndWindow> {
        (self.windows.iter_mut()).find(|window| window.name.eq_ignore_ascii_case(name))
    }

    /// The place of the window of the whole name `name`, of any case.
    pub(crate) fn place_of(&self, name: &str) -> Option<usize> {
        (self.windows.iter()).position(|window| window.name.eq_ignore_ascii_case(name))
    }

    /// Adds `children`, in order, under the window at `parent`, after its own children, so they
    /// draw over them, each made at the file's resolution: a child of no parent under `parent`,
    /// another under the one of its place among `children`, which comes before it; the windows
    /// after them move by their count. The place of the first.
    pub(crate) fn add_children(
        &mut self,
        parent: usize,
        children: impl IntoIterator<Item = WndWindow>,
    ) -> usize {
        let under = |mut at: usize, windows: &[WndWindow]| {
            while let Some(up) = windows[at].parent {
                if up == parent {
                    return true;
                }
                at = up;
            }
            false
        };
        let mut end = parent + 1;
        while end < self.windows.len() && under(end, &self.windows) {
            end += 1;
        }
        let size = self.size;
        let added: Vec<WndWindow> = (children.into_iter().enumerate())
            .map(|(at, child)| {
                let up = child.parent.map_or(parent, |up| {
                    assert!(up < at, "an added window's parent comes before it");
                    end + up
                });
                WndWindow {
                    parent: Some(up),
                    creation: size,
                    ..child
                }
            })
            .collect();
        for window in &mut self.windows[end..] {
            if let Some(up) = &mut window.parent
                && *up >= end
            {
                *up += added.len();
            }
        }
        self.windows.splice(end..end, added);
        end
    }

    /// What the line `trimmed` is: a keyword, or else a field's key, the word before its `=`.
    fn line(trimmed: &str) -> Line<'_> {
        match trimmed {
            "WINDOW" => Line::Window,
            "END" => Line::End,
            "CHILD" | "ENDALLCHILDREN" => Line::Children,
            "STARTLAYOUTBLOCK" => Line::LayoutStart,
            "ENDLAYOUTBLOCK" => Line::LayoutEnd,
            _ => Line::Field(trimmed.split([' ', '\t', '=']).next().unwrap_or(trimmed)),
        }
    }
}

impl WndWindow {
    /// A window of no field read yet, under `parent`, whose `WINDOW` is at `line`.
    fn new(parent: Option<usize>, line: usize) -> Self {
        Self {
            parent,
            kind: WndKind::User,
            name: String::new(),
            rect: [0; 4],
            status: WndStatus::default(),
            font_size: 0,
            label: None,
            text_colors: WndStates::default(),
            draws: WndStates::default(),
            centered: false,
            data: None,
            parts: WndParts::default(),
            drawn: WndDrawn::Drawn,
            creation: [0; 2],
            line,
        }
    }

    /// Reads the field `key` of `value`, its text after the `=` through its `;`, at `line`; a
    /// field the import does not read is passed over.
    fn field(&mut self, key: &str, value: &str, line: usize) -> Result<(), WndError> {
        let bad = || WndError::Value { line };
        let tokens = || value.split(SEPARATORS).filter(|token| !token.is_empty());
        match key {
            "WINDOWTYPE" => {
                let kind = tokens().next().ok_or_else(bad)?;
                self.kind = WndKind::of(kind).ok_or(WndError::Kind { line })?;
            }
            "NAME" => Self::quoted(value)
                .ok_or_else(bad)?
                .clone_into(&mut self.name),
            "DRAWCALLBACK" => {
                let callback = Self::quoted(value).ok_or_else(bad)?;
                self.drawn = if callback == "W3DNoDraw" {
                    WndDrawn::Nothing
                } else {
                    WndDrawn::Drawn
                };
            }
            "TEXT" => {
                let label = Self::quoted(value).ok_or_else(bad)?;
                self.label = (!label.is_empty()).then(|| label.to_owned());
            }
            "STATUS" => {
                let flags = value.trim().trim_end_matches(';').split('+').map(str::trim);
                let mut status = WndStatus::default();
                for flag in flags {
                    match flag {
                        "ENABLED" => status.enabled = true,
                        "IMAGE" => status.image = true,
                        "HIDDEN" => status.hidden = true,
                        "SEE_THRU" => status.see_through = true,
                        "NOINPUT" => status.no_input = true,
                        _ => {}
                    }
                }
                self.status = status;
            }
            "SCREENRECT" => {
                let numbers = Self::labeled(
                    tokens(),
                    &[
                        ("UPPERLEFT", 2),
                        ("BOTTOMRIGHT", 2),
                        ("CREATIONRESOLUTION", 2),
                    ],
                )
                .ok_or_else(bad)?;
                let numbers: Vec<i32> = (numbers.into_iter())
                    .map(i32::try_from)
                    .collect::<Result<_, _>>()
                    .map_err(|_| bad())?;
                let [left, top, right, bottom, width, height] =
                    <[i32; 6]>::try_from(numbers).map_err(|_| bad())?;
                self.rect = [left, top, right, bottom];
                self.creation = [width, height];
            }
            "FONT" => {
                let mut tokens = tokens().skip_while(|&token| token != "SIZE").skip(1);
                let size = tokens.next().ok_or_else(bad)?;
                self.font_size = size.parse().map_err(|_| bad())?;
            }
            "STATICTEXTDATA" => {
                let mut tokens = tokens().skip_while(|&token| token != "CENTERED").skip(1);
                self.centered = tokens.next().ok_or_else(bad)? != "0";
            }
            "TEXTCOLOR" => {
                let labels = [
                    ("ENABLED", 4),
                    ("ENABLEDBORDER", 4),
                    ("DISABLED", 4),
                    ("DISABLEDBORDER", 4),
                    ("HILITE", 4),
                    ("HILITEBORDER", 4),
                ];
                let numbers = Self::labeled(tokens(), &labels).ok_or_else(bad)?;
                let colors = Self::colors(&numbers).ok_or_else(bad)?;
                let [enabled, disabled, hilite] = [0, 2, 4].map(|at| WndColors {
                    color: colors[at],
                    border: colors[at + 1],
                });
                self.text_colors = WndStates {
                    enabled,
                    disabled,
                    hilite,
                };
            }
            "RADIOBUTTONDATA" => {
                let numbers = Self::labeled(tokens(), &[("GROUP", 1)]).ok_or_else(bad)?;
                let group = i32::try_from(numbers[0]).map_err(|_| bad())?;
                self.data = Some(WndData::Radio { group });
            }
            "SLIDERDATA" => {
                let labels = [("MINVALUE", 1), ("MAXVALUE", 1)];
                let numbers = Self::labeled(tokens(), &labels).ok_or_else(bad)?;
                let [least, most] =
                    [numbers[0], numbers[1]].map(|number| i32::try_from(number).map_err(|_| bad()));
                self.data = Some(WndData::Slider {
                    least: least?,
                    most: most?,
                });
            }
            "TEXTENTRYDATA" => {
                let labels = [
                    ("MAXLEN", 1),
                    ("SECRETTEXT", 1),
                    ("NUMERICALONLY", 1),
                    ("ALPHANUMERICALONLY", 1),
                    ("ASCIIONLY", 1),
                ];
                let numbers = Self::labeled(tokens(), &labels).ok_or_else(bad)?;
                self.data = Some(WndData::Entry(WndEntry {
                    most_chars: i32::try_from(numbers[0]).map_err(|_| bad())?,
                    secret: numbers[1] != 0,
                    digits: numbers[2] != 0,
                    alpha_numeric: numbers[3] != 0,
                    ascii: numbers[4] != 0,
                }));
            }
            "LISTBOXDATA" => {
                let mut pairs = Self::pairs(tokens()).ok_or_else(bad)?;
                let flag = |label: &str| -> Result<bool, WndError> {
                    let (_, value) = (pairs.iter())
                        .find(|(seen, _)| *seen == label)
                        .ok_or_else(bad)?;
                    Ok(*value != 0)
                };
                let scroll_bar = flag("SCROLLBAR")?;
                let multi_select = flag("MULTISELECT")?;
                let scroll_if_at_end = flag("SCROLLIFATEND").unwrap_or(false);
                let columns = (pairs.iter())
                    .find(|(label, _)| *label == "COLUMNS")
                    .ok_or_else(bad)?
                    .1;
                pairs.retain(|(label, _)| *label == "COLUMNSWIDTH");
                let column_percents: Vec<i32> = (pairs.into_iter())
                    .map(|(_, width)| i32::try_from(width))
                    .collect::<Result<_, _>>()
                    .map_err(|_| bad())?;
                let expected = if columns > 1 { columns } else { 0 };
                if i64::try_from(column_percents.len()) != Ok(expected) {
                    return Err(bad());
                }
                self.data = Some(WndData::List(WndList {
                    scroll_bar,
                    multi_select,
                    scroll_if_at_end,
                    column_percents,
                }));
            }
            "COMBOBOXDATA" => {
                let labels = [
                    ("ISEDITABLE", 1),
                    ("MAXCHARS", 1),
                    ("MAXDISPLAY", 1),
                    ("ASCIIONLY", 1),
                    ("LETTERSANDNUMBERS", 1),
                ];
                let numbers = Self::labeled(tokens(), &labels).ok_or_else(bad)?;
                self.data = Some(WndData::Combo(WndCombo {
                    editable: numbers[0] != 0,
                    most_shown: i32::try_from(numbers[2]).map_err(|_| bad())?,
                }));
            }
            _ => {
                if let Some(draws) = self.draws_of(key) {
                    *draws = Self::draws(tokens()).ok_or_else(bad)?;
                }
            }
        }
        Ok(())
    }

    /// The text between the first two quotes of `value`; none for a value of fewer.
    fn quoted(value: &str) -> Option<&str> {
        let (_, rest) = value.split_once('"')?;
        let (quoted, _) = rest.split_once('"')?;
        Some(quoted)
    }

    /// The draw data `key` names, of the window or of one of its gadget's parts; none for a key
    /// the import does not read.
    fn draws_of(&mut self, key: &str) -> Option<&mut Vec<WndDraw>> {
        let parts = &mut self.parts;
        Some(match key {
            "ENABLEDDRAWDATA" => &mut self.draws.enabled,
            "DISABLEDDRAWDATA" => &mut self.draws.disabled,
            "HILITEDRAWDATA" => &mut self.draws.hilite,
            "LISTBOXENABLEDUPBUTTONDRAWDATA" => &mut parts.up.enabled,
            "LISTBOXDISABLEDUPBUTTONDRAWDATA" => &mut parts.up.disabled,
            "LISTBOXHILITEUPBUTTONDRAWDATA" => &mut parts.up.hilite,
            "LISTBOXENABLEDDOWNBUTTONDRAWDATA" => &mut parts.down.enabled,
            "LISTBOXDISABLEDDOWNBUTTONDRAWDATA" => &mut parts.down.disabled,
            "LISTBOXHILITEDOWNBUTTONDRAWDATA" => &mut parts.down.hilite,
            "LISTBOXENABLEDSLIDERDRAWDATA" => &mut parts.track.enabled,
            "LISTBOXDISABLEDSLIDERDRAWDATA" => &mut parts.track.disabled,
            "LISTBOXHILITESLIDERDRAWDATA" => &mut parts.track.hilite,
            "SLIDERTHUMBENABLEDDRAWDATA" => &mut parts.thumb.enabled,
            "SLIDERTHUMBDISABLEDDRAWDATA" => &mut parts.thumb.disabled,
            "SLIDERTHUMBHILITEDRAWDATA" => &mut parts.thumb.hilite,
            "COMBOBOXDROPDOWNBUTTONENABLEDDRAWDATA" => &mut parts.drop_down.enabled,
            "COMBOBOXDROPDOWNBUTTONDISABLEDDRAWDATA" => &mut parts.drop_down.disabled,
            "COMBOBOXDROPDOWNBUTTONHILITEDRAWDATA" => &mut parts.drop_down.hilite,
            "COMBOBOXEDITBOXENABLEDDRAWDATA" => &mut parts.edit_box.enabled,
            "COMBOBOXEDITBOXDISABLEDDRAWDATA" => &mut parts.edit_box.disabled,
            "COMBOBOXEDITBOXHILITEDRAWDATA" => &mut parts.edit_box.hilite,
            "COMBOBOXLISTBOXENABLEDDRAWDATA" => &mut parts.list.enabled,
            "COMBOBOXLISTBOXDISABLEDDRAWDATA" => &mut parts.list.disabled,
            "COMBOBOXLISTBOXHILITEDRAWDATA" => &mut parts.list.hilite,
            _ => return None,
        })
    }

    /// The pairs of `tokens`, each a label and its number; none for a token where a number
    /// should be that is not one.
    fn pairs<'t>(mut tokens: impl Iterator<Item = &'t str>) -> Option<Vec<(&'t str, i64)>> {
        let mut pairs = Vec::new();
        while let Some(label) = tokens.next() {
            pairs.push((label, tokens.next()?.parse().ok()?));
        }
        Some(pairs)
    }

    /// The numbers after each label of `labels`, in order, each its count of them; none when a
    /// label is not in its place or a number is none.
    fn labeled<'t>(
        mut tokens: impl Iterator<Item = &'t str>,
        labels: &[(&str, usize)],
    ) -> Option<Vec<i64>> {
        let mut numbers = Vec::with_capacity(labels.iter().map(|(_, count)| count).sum());
        for &(label, count) in labels {
            if tokens.next()? != label {
                return None;
            }
            for _ in 0..count {
                numbers.push(tokens.next()?.parse().ok()?);
            }
        }
        Some(numbers)
    }

    /// `numbers` as colors, four channels each; none for a channel past a byte.
    fn colors(numbers: &[i64]) -> Option<Vec<[u8; 4]>> {
        let (channels, rest) = numbers.as_chunks::<4>();
        if !rest.is_empty() {
            return None;
        }
        (channels.iter())
            .map(|&[r, g, b, a]| {
                let byte = |channel: i64| u8::try_from(channel).ok();
                Some([byte(r)?, byte(g)?, byte(b)?, byte(a)?])
            })
            .collect()
    }

    /// A state's draw data of `tokens`, up to `MOST_DRAWS` entries, each its image, its color and
    /// its border's; none for an entry not of that form.
    fn draws<'t>(mut tokens: impl Iterator<Item = &'t str>) -> Option<Vec<WndDraw>> {
        let mut draws = Vec::with_capacity(MOST_DRAWS);
        while draws.len() < MOST_DRAWS {
            let Some(label) = tokens.next() else {
                break;
            };
            if label != "IMAGE" {
                return None;
            }
            let image = tokens.next()?;
            let labels = [("COLOR", 4), ("BORDERCOLOR", 4)];
            let numbers = Self::labeled(&mut tokens, &labels)?;
            let colors = Self::colors(&numbers)?;
            draws.push(WndDraw {
                image: (image != "NoImage").then(|| image.to_owned()),
                colors: WndColors {
                    color: colors[0],
                    border: colors[1],
                },
            });
        }
        Some(draws)
    }

    /// A window the import adds, of no name, at `rect`, that draws the mapped image `image`
    /// stretched over it in every state and takes no input, as a control bar's scheme draws an
    /// image part; a root until it is added under a parent.
    pub(crate) fn image(rect: [i32; 4], image: &str) -> Self {
        let draw = vec![WndDraw {
            image: Some(image.to_owned()),
            colors: WndColors::default(),
        }];
        Self {
            rect,
            status: WndStatus {
                enabled: true,
                image: true,
                no_input: true,
                ..WndStatus::default()
            },
            draws: WndStates {
                enabled: draw.clone(),
                disabled: draw.clone(),
                hilite: draw,
            },
            ..Self::new(None, 0)
        }
    }

    /// Draws the image of each state `images` names in place of the first of its draw data, a
    /// state of none kept, and draws its images, as `GadgetButtonSetEnabledImage` and its kin
    /// set a button's.
    pub(crate) fn set_images(&mut self, images: WndStates<Option<&str>>) {
        self.status.image = true;
        let states = [
            (&mut self.draws.enabled, images.enabled),
            (&mut self.draws.disabled, images.disabled),
            (&mut self.draws.hilite, images.hilite),
        ];
        for (draws, image) in states {
            let Some(image) = image else {
                continue;
            };
            match draws.first_mut() {
                Some(first) => first.image = Some(image.to_owned()),
                None => draws.push(WndDraw {
                    image: Some(image.to_owned()),
                    colors: WndColors::default(),
                }),
            }
        }
    }

    /// Its own name, past its file's name and the colon.
    pub(crate) fn own_name(&self) -> &str {
        self.name.split_once(':').map_or(&self.name, |(_, own)| own)
    }

    /// The `place`th entry of the draw data of each state, of its image's name alone.
    pub(crate) fn images(&self, place: usize) -> WndStates<Option<&str>> {
        fn image(draws: &[WndDraw], place: usize) -> Option<&str> {
            draws.get(place)?.image.as_deref()
        }
        WndStates {
            enabled: image(&self.draws.enabled, place),
            disabled: image(&self.draws.disabled, place),
            hilite: image(&self.draws.hilite, place),
        }
    }
}

impl WndKind {
    /// The kind `WINDOWTYPE` names; none for a name of no kind.
    fn of(name: &str) -> Option<Self> {
        Some(match name {
            "USER" => Self::User,
            "PUSHBUTTON" => Self::PushButton,
            "STATICTEXT" => Self::StaticText,
            "CHECKBOX" => Self::CheckBox,
            "RADIOBUTTON" => Self::RadioButton,
            "SCROLLLISTBOX" => Self::ScrollListBox,
            "ENTRYFIELD" => Self::EntryField,
            "COMBOBOX" => Self::ComboBox,
            "HORZSLIDER" => Self::HorzSlider,
            "VERTSLIDER" => Self::VertSlider,
            "PROGRESSBAR" => Self::ProgressBar,
            "TABCONTROL" => Self::TabControl,
            _ => return None,
        })
    }
}

#[cfg(test)]
pub(crate) mod samples {
    /// A window of the kind `kind` and the whole name `name` at `rect` of 800 by 600, of the
    /// status `status`, a font of 10 points, its text's colors, the fields `fields`, and the
    /// children `children`.
    pub(crate) fn window(
        kind: &str,
        name: &str,
        rect: [i32; 4],
        status: &str,
        fields: &str,
        children: &[String],
    ) -> String {
        let [left, top, right, bottom] = rect;
        let mut text = format!(
            "WINDOW\n  WINDOWTYPE = {kind};\n  SCREENRECT = UPPERLEFT: {left} {top},\n    \
             BOTTOMRIGHT: {right} {bottom},\n    CREATIONRESOLUTION: 800 600;\n  \
             NAME = \"{name}\";\n  STATUS = {status};\n  \
             FONT = NAME: \"Arial\", SIZE: 10, BOLD: 0;\n  \
             TEXTCOLOR = ENABLED: 254 254 254 255, ENABLEDBORDER: 0 0 0 255,\n    \
             DISABLED: 1 1 1 255, DISABLEDBORDER: 2 2 2 255,\n    \
             HILITE: 3 3 3 255, HILITEBORDER: 4 4 4 255;\n{fields}"
        );
        for child in children {
            text.push_str("  CHILD\n");
            text.push_str(child);
        }
        if !children.is_empty() {
            text.push_str("  ENDALLCHILDREN\n");
        }
        text.push_str("END\n");
        text
    }

    /// A state's draw data of `images` at their places, the rest of no image, each of a color of
    /// no alpha.
    pub(crate) fn draws(state: &str, images: &[(usize, &str)]) -> String {
        let entry = |place: usize| {
            let image = images
                .iter()
                .find(|(at, _)| *at == place)
                .map_or("NoImage", |(_, image)| image);
            format!("IMAGE: {image}, COLOR: 255 255 255 0, BORDERCOLOR: 255 255 255 0")
        };
        let entries: Vec<String> = (0..9).map(entry).collect();
        format!("  {state}DRAWDATA = {};\n", entries.join(",\n    "))
    }

    /// `Window\Menus\Victorious.wnd` or `Defeat.wnd` of the fixture install, named `file`: a
    /// root filled in blue, and its child, which draws the image `image`.
    pub(crate) fn banner(file: &str, image: &str) -> String {
        let fill = "  ENABLEDDRAWDATA = IMAGE: NoImage, COLOR: 47 55 168 255, \
                    BORDERCOLOR: 47 55 168 255;\n";
        let picture = window(
            "USER",
            &format!("{file}.wnd:{file}"),
            [99, 123, 699, 342],
            "ENABLED+IMAGE",
            &draws("ENABLED", &[(0, image)]),
            &[],
        );
        let root = window(
            "USER",
            &format!("{file}.wnd:"),
            [96, 120, 702, 345],
            "ENABLED",
            fill,
            &[picture],
        );
        format!(
            "FILE_VERSION = 2;\nSTARTLAYOUTBLOCK\n  LAYOUTINIT = [None];\nENDLAYOUTBLOCK\n{root}"
        )
    }

    /// `Window\Menus\MainMenu.wnd` of the fixture install, of its drop-downs and their
    /// buttons, each labeled by its name, but those `missing` names: the main drop-down's single
    /// player, multiplayer, load and replay, options and exit; the single player's back and
    /// skirmish; the multiplayer's network; and each other's back.
    pub(crate) fn main_menu(missing: &[&str]) -> String {
        let button = |name: &str, top: i32| {
            window(
                "PUSHBUTTON",
                &format!("MainMenu.wnd:{name}"),
                [540, top, 748, top + 36],
                "ENABLED+IMAGE",
                &format!("  TEXT = \"GUI:{name}\";\n"),
                &[],
            )
        };
        let menu = |name: &str, buttons: &[&str]| {
            let children: Vec<String> = (buttons.iter().zip(0..))
                .filter(|(own, _)| !missing.contains(own))
                .map(|(own, at)| button(own, 116 + 40 * at))
                .collect();
            window(
                "USER",
                &format!("MainMenu.wnd:{name}"),
                [532, 108, 756, 400],
                "ENABLED",
                "",
                &children,
            )
        };
        let menus = [
            menu(
                "MapBorder2",
                &[
                    "ButtonSinglePlayer",
                    "ButtonMultiplayer",
                    "ButtonLoadReplay",
                    "ButtonOptions",
                    "ButtonExit",
                ],
            ),
            menu(
                "MapBorder",
                &[
                    "ButtonSkirmish",
                    "ButtonSingleBack",
                    "ButtonUSA",
                    "ButtonGLA",
                    "ButtonChina",
                ],
            ),
            menu("MapBorder1", &["ButtonNetwork", "ButtonMultiBack"]),
            menu("MapBorder3", &["ButtonLoadReplayBack"]),
            menu(
                "MapBorder4",
                &["ButtonDiffBack", "ButtonEasy", "ButtonMedium", "ButtonHard"],
            ),
        ];
        let root = window(
            "USER",
            "MainMenu.wnd:MainMenuParent",
            [0, 0, 800, 600],
            "ENABLED",
            "",
            &menus,
        );
        format!(
            "FILE_VERSION = 2;\nSTARTLAYOUTBLOCK\n  LAYOUTINIT = [None];\nENDLAYOUTBLOCK\n{root}"
        )
    }

    /// The layouts of the skirmish's setup and of its map list of the fixture install: of each
    /// window a setup binds, disables, hides or covers, but those `missing` names, its name and no
    /// look, a player slot's and a start's eight, in no order the import reads.
    pub(crate) fn skirmish_setup(missing: &[&str]) -> [String; 2] {
        let single = [
            "ButtonStart",
            "ButtonBack",
            "SliderGameSpeed",
            "TextEntryPlayerName",
            "CheckboxLimitSuperweapons",
            "ComboBoxStartingCash",
            "StaticTextLosses",
            "StaticTextLossesValue",
            "StaticTextWins",
            "StaticTextWinsValue",
            "StaticTextStreak",
            "StaticTextStreakValue",
            "StaticTextBestStreak",
            "StaticTextBestStreakValue",
            "ButtonSelectMap",
            "TextEntryMapDisplay",
            "MapWindow",
            "StaticTextMapPreview",
            "StaticTextTeam",
            "StaticTextFaction",
            "StaticTextColor",
        ];
        let each = [
            "ButtonMapStartPosition",
            "ComboBoxPlayer",
            "ComboBoxColor",
            "ComboBoxPlayerTemplate",
            "ComboBoxTeam",
        ];
        let list = [
            "ListboxMap",
            "ButtonOK",
            "ButtonBack",
            "RadioButtonSystemMaps",
            "RadioButtonUserMaps",
            "WinMapPreview",
        ];
        let layout = |file: &str, single: &[&str], each: &[&str]| {
            let slots =
                (each.iter()).flat_map(|own| (0..8).map(move |slot| format!("{own}{slot}")));
            let names = (single.iter().map(|own| (*own).to_owned())).chain(slots);
            let children: Vec<String> = names
                .filter(|own| !missing.contains(&own.as_str()))
                .map(|own| {
                    let name = format!("{file}.wnd:{own}");
                    window("USER", &name, [10, 10, 90, 30], "ENABLED", "", &[])
                })
                .collect();
            let root = format!("{file}.wnd:{file}Parent");
            let root = window("USER", &root, [0, 0, 800, 600], "ENABLED", "", &children);
            format!(
                "FILE_VERSION = 2;\nSTARTLAYOUTBLOCK\n  LAYOUTINIT = [None];\nENDLAYOUTBLOCK\n{root}"
            )
        };
        [
            layout("SkirmishGameOptionsMenu", &single, &each),
            layout("SkirmishMapSelectMenu", &list, &each[..1]),
        ]
    }

    /// `Window\Menus\OptionsMenu.wnd` of the fixture install, but the windows `missing` names: its
    /// sliders of the music, the sounds and the voices, from 0 to 100, and of the scroll, from 10
    /// to 145, each of two boxes' images; its accept, back, defaults and keys buttons; a check box
    /// of the alternate mouse; and the hidden window of the advanced display options, holding a
    /// check box of the shadows.
    pub(crate) fn options_menu(missing: &[&str]) -> String {
        let named = |own: &str| format!("OptionsMenu.wnd:{own}");
        let slider = |own: &str, least: i32, most: i32| {
            let fields = format!(
                "  SLIDERDATA = MINVALUE: {least}, MAXVALUE: {most};\n{}",
                draws("DISABLED", &[(0, "Victorious"), (1, "Defeat")])
            );
            window(
                "HORZSLIDER",
                &named(own),
                [404, 128, 612, 154],
                "ENABLED+IMAGE",
                &fields,
                &[],
            )
        };
        let button = |own: &str| {
            let fields = format!("  TEXT = \"GUI:{own}\";\n");
            window(
                "PUSHBUTTON",
                &named(own),
                [10, 10, 90, 30],
                "ENABLED",
                &fields,
                &[],
            )
        };
        let check = |own: &str| {
            let fields = draws("ENABLED", &[(1, "Victorious"), (2, "Defeat")]);
            window(
                "CHECKBOX",
                &named(own),
                [10, 40, 110, 60],
                "ENABLED+IMAGE",
                &fields,
                &[],
            )
        };
        let advanced = window(
            "USER",
            &named("WinAdvancedDisplayOptions"),
            [100, 100, 700, 500],
            "ENABLED+HIDDEN",
            "",
            &[check("Check3DShadows")],
        );
        let children = [
            ("SliderMusicVolume", slider("SliderMusicVolume", 0, 100)),
            ("SliderSFXVolume", slider("SliderSFXVolume", 0, 100)),
            ("SliderVoiceVolume", slider("SliderVoiceVolume", 0, 100)),
            ("SliderScrollSpeed", slider("SliderScrollSpeed", 10, 145)),
            ("ButtonAccept", button("ButtonAccept")),
            ("ButtonBack", button("ButtonBack")),
            ("ButtonDefaults", button("ButtonDefaults")),
            ("ButtonKeyboardOptions", button("ButtonKeyboardOptions")),
            ("CheckAlternateMouse", check("CheckAlternateMouse")),
            ("WinAdvancedDisplayOptions", advanced),
        ];
        let children: Vec<String> = (children.into_iter())
            .filter(|(own, _)| !missing.contains(own))
            .map(|(_, child)| child)
            .collect();
        let root = window(
            "USER",
            &named("OptionsMenuParent"),
            [0, 0, 800, 600],
            "ENABLED",
            "",
            &children,
        );
        format!(
            "FILE_VERSION = 2;\nSTARTLAYOUTBLOCK\n  LAYOUTINIT = [None];\nENDLAYOUTBLOCK\n{root}"
        )
    }

    /// `Window\Menus\LanLobbyMenu.wnd` of the fixture install, but the windows `missing` names:
    /// its lists of games, of players and of the chat, each of two columns, 70 and 30 wide; its
    /// chat's and the player's name's entries, of an image; the game's information, at its
    /// rectangle in the game's; and its buttons host, join, direct connect, back, clear and
    /// emote.
    pub(crate) fn lan_lobby(missing: &[&str]) -> String {
        let named = |own: &str| format!("LanLobbyMenu.wnd:{own}");
        let rect = [10, 10, 190, 130];
        let plain = |kind: &str, own: &str| window(kind, &named(own), rect, "ENABLED", "", &[]);
        let list = |own: &str| {
            let fields = "  LISTBOXDATA = SCROLLBAR: 0, MULTISELECT: 0, COLUMNS: 2, \
                          COLUMNSWIDTH: 70, COLUMNSWIDTH: 30, FORCESELECT: 0;\n";
            window("SCROLLLISTBOX", &named(own), rect, "ENABLED", fields, &[])
        };
        let entry = |own: &str| {
            let fields = format!(
                "  TEXTENTRYDATA = MAXLEN: 12, SECRETTEXT: 0, NUMERICALONLY: 0, \
                 ALPHANUMERICALONLY: 0, ASCIIONLY: 0;\n{}",
                draws("ENABLED", &[(0, "Victorious")])
            );
            window(
                "ENTRYFIELD",
                &named(own),
                rect,
                "ENABLED+IMAGE",
                &fields,
                &[],
            )
        };
        let children = [
            ("ListboxGames", list("ListboxGames")),
            ("ListboxPlayers", list("ListboxPlayers")),
            (
                "ListboxChatWindowLanLobby",
                list("ListboxChatWindowLanLobby"),
            ),
            ("TextEntryChat", entry("TextEntryChat")),
            ("TextEntryPlayerName", entry("TextEntryPlayerName")),
            (
                "StaticTextGameInfo",
                window(
                    "STATICTEXT",
                    &named("StaticTextGameInfo"),
                    [521, 130, 753, 310],
                    "ENABLED+NOINPUT",
                    "",
                    &[],
                ),
            ),
            ("ButtonHost", plain("PUSHBUTTON", "ButtonHost")),
            ("ButtonJoin", plain("PUSHBUTTON", "ButtonJoin")),
            (
                "ButtonDirectConnect",
                plain("PUSHBUTTON", "ButtonDirectConnect"),
            ),
            ("ButtonBack", plain("PUSHBUTTON", "ButtonBack")),
            ("ButtonClear", plain("PUSHBUTTON", "ButtonClear")),
            ("ButtonEmote", plain("PUSHBUTTON", "ButtonEmote")),
        ];
        let children: Vec<String> = (children.into_iter())
            .filter(|(own, _)| !missing.contains(own))
            .map(|(_, child)| child)
            .collect();
        let root = window(
            "USER",
            &named("LanLobbyMenuParent"),
            [0, 0, 800, 600],
            "ENABLED",
            "",
            &children,
        );
        format!(
            "FILE_VERSION = 2;\nSTARTLAYOUTBLOCK\n  LAYOUTINIT = [None];\nENDLAYOUTBLOCK\n{root}"
        )
    }

    /// `Window\Menus\GameInfoWindow.wnd` of the fixture install, at the game's rectangles: its
    /// parent; the list of its players, of two columns, 15 and 85 wide; its host's name and its
    /// map's, each of a text no label of the game's spells; and the label of its map, of no own
    /// name.
    pub(crate) fn game_info() -> String {
        let named = |own: &str| format!("GameInfoWindow.wnd:{own}");
        let text = |own: &str, rect, label: &str| {
            let fields = format!("  TEXT = \"{label}\";\n");
            window("STATICTEXT", &named(own), rect, "ENABLED", &fields, &[])
        };
        let list = "  LISTBOXDATA = SCROLLBAR: 0, MULTISELECT: 0, COLUMNS: 2, \
                    COLUMNSWIDTH: 15, COLUMNSWIDTH: 85, FORCESELECT: 0;\n";
        let children = [
            window(
                "SCROLLLISTBOX",
                &named("ListBoxPlayers"),
                [292, 196, 516, 304],
                "ENABLED",
                list,
                &[],
            ),
            text("", [292, 152, 360, 180], "GUI:MapName:"),
            text("StaticTextMapName", [360, 152, 516, 180], "<MapName>"),
            text("StaticTextGameName", [360, 132, 516, 152], "<GameName>"),
        ];
        let root = window(
            "USER",
            &named("ParentGameInfo"),
            [288, 128, 520, 308],
            "ENABLED",
            "",
            &children,
        );
        format!(
            "FILE_VERSION = 2;\nSTARTLAYOUTBLOCK\n  LAYOUTINIT = [None];\nENDLAYOUTBLOCK\n{root}"
        )
    }

    /// `Window\Menus\ScoreScreen.wnd` of the fixture install: a root of the menu's ruler; a
    /// heading labeled `GUI:UnitsBuilt`; its leave button, of three images and labeled
    /// `GUI:MainMenu`; its buddies' button, filled; its chat, a list box holding a window; and a
    /// row of a player's name, its seven cells, its observer's mark and its faction's icon.
    pub(crate) fn score_screen() -> String {
        let static_text = |name: &str, rect, label: &str, centered: u8| {
            window(
                "STATICTEXT",
                &format!("ScoreScreen.wnd:{name}"),
                rect,
                "ENABLED+NOINPUT",
                &format!("  TEXT = \"{label}\";\n  STATICTEXTDATA = CENTERED: {centered};\n"),
                &[],
            )
        };
        let leave = window(
            "PUSHBUTTON",
            "ScoreScreen.wnd:ButtonOk",
            [620, 552, 748, 588],
            "ENABLED+IMAGE",
            &format!(
                "  TEXT = \"GUI:MainMenu\";\n{}{}",
                draws(
                    "ENABLED",
                    &[
                        (0, "Buttons-Left"),
                        (5, "Buttons-Middle"),
                        (6, "Buttons-Right")
                    ]
                ),
                draws(
                    "HILITE",
                    &[(0, "Buttons-Left"), (5, "Lost"), (6, "Buttons-Right")]
                ),
            ),
            &[],
        );
        let buddies = window(
            "PUSHBUTTON",
            "ScoreScreen.wnd:ButtonBuddy",
            [252, 552, 425, 588],
            "ENABLED",
            "  TEXT = \"GUI:Buddies\";\n  ENABLEDDRAWDATA = IMAGE: NoImage, COLOR: 1 2 3 255, \
             BORDERCOLOR: 4 5 6 255;\n",
            &[],
        );
        let chat = window(
            "SCROLLLISTBOX",
            "ScoreScreen.wnd:ListboxChatWindowScoreScreen",
            [69, 387, 735, 508],
            "ENABLED",
            "",
            &[window(
                "USER",
                "ScoreScreen.wnd:InChat",
                [70, 388, 80, 398],
                "ENABLED",
                "",
                &[],
            )],
        );
        let mut children = vec![
            static_text(
                "StaticTextUnitsBuilt",
                [184, 33, 258, 65],
                "GUI:UnitsBuilt",
                1,
            ),
            leave,
            buddies,
            chat,
            static_text("StaticTextPlayer0", [65, 124, 189, 156], "PlayerName", 0),
        ];
        let cells = [
            "UnitsBuilt",
            "UnitsLost",
            "UnitsDestroyed",
            "BuildingsBuilt",
            "BuildingsLost",
            "BuildingsDestroyed",
            "Resources",
        ];
        for (at, cell) in (0..).zip(cells) {
            let left = 186 + 72 * at;
            children.push(static_text(
                &format!("StaticText{cell}0"),
                [left, 124, left + 72, 156],
                "##",
                1,
            ));
        }
        children.push(static_text(
            "StaticTextObserver0",
            [193, 124, 738, 156],
            "GUI:Observer",
            1,
        ));
        children.push(window(
            "USER",
            "ScoreScreen.wnd:GameWindowWinner0",
            [43, 129, 68, 151],
            "ENABLED+IMAGE+NOINPUT",
            &draws("ENABLED", &[]),
            &[],
        ));
        window(
            "USER",
            "ScoreScreen.wnd:ParentScoreScreen",
            [0, 0, 800, 600],
            "ENABLED+IMAGE+NOINPUT",
            &draws("ENABLED", &[(0, "MainMenuRuler")]),
            &children,
        )
    }

    /// `Data\INI\MappedImages\HandCreated\Window.ini` of the fixture install: the images its
    /// layouts draw, each of the sign's texture, and America's icon.
    /// `Window\ControlBar.wnd` of the fixture install: its parent, the background marker and its
    /// command window of 14 buttons, hidden; the site's window, hidden, its cancel button and its
    /// text; the observer's window; the minimap's; the right HUD, of the queue's 9 buttons and the
    /// portrait; the bar's buttons; the foreground marker; and the money, the power bar, the
    /// minimizing button, the attack's light and the experience bar.
    pub(crate) fn control_bar() -> String {
        let named = |own: &str| format!("ControlBar.wnd:{own}");
        let plain = |kind: &str, own: &str, rect: [i32; 4], status: &str, children: &[String]| {
            window(kind, &named(own), rect, status, "", children)
        };
        let buttons = |own: &str, count: i32, left: i32| -> Vec<String> {
            (1..=count)
                .map(|at| {
                    let rect = [left + 10 * at, 500, left + 10 * at + 8, 508];
                    plain("PUSHBUTTON", &format!("{own}{at:02}"), rect, "ENABLED", &[])
                })
                .collect()
        };
        let command = plain(
            "USER",
            "CommandWindow",
            [198, 492, 606, 592],
            "ENABLED+HIDDEN+SEE_THRU",
            &buttons("ButtonCommand", 14, 200),
        );
        let site = plain(
            "USER",
            "UnderConstructionWindow",
            [189, 492, 606, 592],
            "ENABLED+HIDDEN+SEE_THRU",
            &[
                plain(
                    "PUSHBUTTON",
                    "ButtonCancelConstruction",
                    [252, 520, 308, 568],
                    "ENABLED",
                    &[],
                ),
                plain(
                    "STATICTEXT",
                    "UnderConstructionDesc",
                    [312, 520, 597, 544],
                    "ENABLED",
                    &[],
                ),
            ],
        );
        let queue = plain(
            "USER",
            "ProductionQueueWindow",
            [614, 428, 762, 592],
            "ENABLED+SEE_THRU",
            &buttons("ButtonQueue", 9, 610),
        );
        let portrait = plain(
            "USER",
            "WinUnitSelected",
            [614, 428, 762, 592],
            "ENABLED",
            &[],
        );
        let right = plain(
            "USER",
            "RightHUD",
            [614, 428, 760, 592],
            "ENABLED",
            &[queue, portrait],
        );
        let children = [
            plain(
                "USER",
                "BackgroundMarker",
                [8, 595, 13, 600],
                "ENABLED+NOINPUT",
                &[],
            ),
            command,
            site,
            plain(
                "USER",
                "ObserverPlayerInfoWindow",
                [198, 492, 606, 592],
                "ENABLED+SEE_THRU",
                &[],
            ),
            plain("USER", "LeftHUD", [7, 443, 174, 595], "ENABLED", &[]),
            right,
            plain(
                "PUSHBUTTON",
                "ButtonIdleWorker",
                [184, 516, 222, 541],
                "IMAGE",
                &[],
            ),
            plain(
                "PUSHBUTTON",
                "ButtonPlaceBeacon",
                [184, 545, 222, 565],
                "ENABLED",
                &[],
            ),
            plain(
                "PUSHBUTTON",
                "PopupCommunicator",
                [184, 568, 222, 589],
                "ENABLED",
                &[],
            ),
            plain(
                "PUSHBUTTON",
                "ButtonOptions",
                [1, 1, 2, 2],
                "ENABLED+IMAGE",
                &[],
            ),
            plain(
                "USER",
                "ForegroundMarker",
                [0, 595, 5, 600],
                "ENABLED+NOINPUT",
                &[],
            ),
            plain(
                "PUSHBUTTON",
                "ButtonGeneral",
                [719, 432, 792, 474],
                "ENABLED",
                &[],
            ),
            plain(
                "STATICTEXT",
                "MoneyDisplay",
                [360, 438, 439, 456],
                "ENABLED",
                &[],
            ),
            plain("USER", "PowerWindow", [260, 470, 544, 480], "ENABLED", &[]),
            plain(
                "PUSHBUTTON",
                "ButtonLarge",
                [646, 432, 714, 473],
                "ENABLED",
                &[],
            ),
            plain(
                "USER",
                "WinUAttack",
                [122, 412, 140, 461],
                "ENABLED+IMAGE",
                &[],
            ),
            plain(
                "USER",
                "ExpBarForeground",
                [600, 580, 787, 591],
                "ENABLED+IMAGE",
                &[],
            ),
        ];
        let root = plain(
            "USER",
            "ControlBarParent",
            [0, 416, 799, 599],
            "ENABLED+SEE_THRU",
            &children,
        );
        format!(
            "FILE_VERSION = 2;\nSTARTLAYOUTBLOCK\n  LAYOUTINIT = [None];\nENDLAYOUTBLOCK\n{root}"
        )
    }

    /// `Window\GenPowersShortcutBarUS.wnd` of the fixture install: its parent, see-through, and
    /// its 3 buttons, each in its frame, from the bottom up.
    pub(crate) fn power_shortcuts() -> String {
        let named = |own: &str| format!("GenPowersShortcutBarUS.wnd:{own}");
        let frames: Vec<String> = (1..=3)
            .map(|at| {
                let top = 430 - 40 * at;
                let button = window(
                    "PUSHBUTTON",
                    &named(&format!("ButtonCommand{at}")),
                    [753, top + 6, 792, top + 34],
                    "ENABLED+IMAGE",
                    "",
                    &[],
                );
                window(
                    "USER",
                    &named(&format!("ButtonParent{at}")),
                    [752, top, 800, top + 40],
                    "ENABLED+IMAGE",
                    "",
                    &[button],
                )
            })
            .collect();
        let root = window(
            "USER",
            &named("GenPowersShortcutBarParent"),
            [752, 3, 800, 429],
            "ENABLED+SEE_THRU",
            "",
            &frames,
        );
        format!(
            "FILE_VERSION = 2;\nSTARTLAYOUTBLOCK\n  LAYOUTINIT = [None];\nENDLAYOUTBLOCK\n{root}"
        )
    }

    /// The chat's layout, as `InGameChat.wnd` lays it: its parent, its entry field of 64
    /// characters drawn in colors, its label of whom a line is to, and its clear button.
    pub(crate) fn in_game_chat() -> String {
        let named = |own: &str| format!("InGameChat.wnd:{own}");
        let entry = window(
            "ENTRYFIELD",
            &named("TextEntryChat"),
            [96, 384, 568, 408],
            "ENABLED",
            "  TEXT = \"Entry\";\n  TEXTENTRYDATA = MAXLEN: 64, SECRETTEXT: 0, \
             NUMERICALONLY: 0, ALPHANUMERICALONLY: 0, ASCIIONLY: 0;\n  \
             ENABLEDDRAWDATA = IMAGE: NoImage, COLOR: 2 2 2 102, BORDERCOLOR: 2 2 2 255;\n",
            &[],
        );
        let label = window(
            "STATICTEXT",
            &named("StaticTextChatType"),
            [16, 384, 96, 408],
            "ENABLED",
            "  TEXT = \"Static Text\";\n",
            &[],
        );
        let clear = window(
            "PUSHBUTTON",
            &named("ButtonClear"),
            [572, 384, 648, 408],
            "ENABLED",
            "  TEXT = \"GUI:Clear\";\n",
            &[],
        );
        let root = window(
            "USER",
            &named("ParentInGameChat"),
            [8, 376, 656, 416],
            "ENABLED",
            "",
            &[entry, label, clear],
        );
        format!(
            "FILE_VERSION = 2;\nSTARTLAYOUTBLOCK\n  LAYOUTINIT = [None];\nENDLAYOUTBLOCK\n{root}"
        )
    }

    /// `Diplomacy.wnd` of two rows, each of its four texts and its two mute buttons, the
    /// mute's title, the close button and the two tabs.
    pub(crate) fn diplomacy() -> String {
        let named = |own: &str| format!("Diplomacy.wnd:{own}");
        let text = |own: &str, label: &str, rect| {
            let fields = format!("  TEXT = \"{label}\";\n");
            window("STATICTEXT", &named(own), rect, "ENABLED", &fields, &[])
        };
        let button = |own: &str, rect| window("PUSHBUTTON", &named(own), rect, "ENABLED", "", &[]);
        let mut rows = Vec::new();
        for row in 0..2 {
            let top = 94 + 32 * row;
            let bottom = top + 24;
            rows.push(text(
                &format!("StaticTextPlayer{row}"),
                "GUI:Monkey",
                [16, top, 176, bottom],
            ));
            rows.push(text(
                &format!("StaticTextSide{row}"),
                "GUI:Monkey",
                [180, top, 410, bottom],
            ));
            rows.push(text(
                &format!("StaticTextTeam{row}"),
                "Team:0",
                [414, top, 458, bottom],
            ));
            rows.push(text(
                &format!("StaticTextStatus{row}"),
                "GUI:Monkey",
                [462, top, 554, bottom],
            ));
            rows.push(button(&format!("ButtonMute{row}"), [558, top, 582, bottom]));
            rows.push(button(
                &format!("ButtonUnMute{row}"),
                [558, top, 582, bottom],
            ));
        }
        rows.push(text("StaticTextMuteTitle", "GUI:Mute", [552, 62, 590, 86]));
        let in_game = window(
            "USER",
            &named("InGameParent"),
            [8, 34, 595, 362],
            "ENABLED",
            "",
            &rows,
        );
        let tab = |own: &str, label: &str, rect| {
            let fields = format!("  RADIOBUTTONDATA = GROUP: 1;\n  TEXT = \"{label}\";\n");
            window("RADIOBUTTON", &named(own), rect, "ENABLED", &fields, &[])
        };
        let root = window(
            "USER",
            &named("Parent"),
            [4, 4, 600, 401],
            "DRAGABLE+ENABLED",
            "",
            &[
                button("ButtonHide", [501, 370, 593, 397]),
                in_game,
                tab("RadioButtonInGame", "GUI:InGameDiplomacy", [8, 8, 200, 30]),
                tab(
                    "RadioButtonBuddies",
                    "ControlBar:Communicator",
                    [204, 8, 396, 30],
                ),
            ],
        );
        format!(
            "FILE_VERSION = 2;\nSTARTLAYOUTBLOCK\n  LAYOUTINIT = [None];\nENDLAYOUTBLOCK\n{root}"
        )
    }

    pub(crate) const IMAGES: &str = "MappedImage Victorious\n Texture = Sign.tga\n \
        Coords = Left:0 Top:0 Right:4 Bottom:2\nEnd\n\
        MappedImage Defeat\n Texture = Sign.tga\n Coords = Left:0 Top:2 Right:4 Bottom:4\nEnd\n\
        MappedImage MutiPlayer_ScoreScreen\n Texture = Sign.tga\n \
        Coords = Left:0 Top:0 Right:4 Bottom:4\nEnd\n\
        MappedImage Buttons-Left\n Texture = Sign.tga\n Coords = Left:0 Top:0 Right:1 Bottom:4\nEnd\n\
        MappedImage Buttons-Middle\n Texture = Sign.tga\n \
        Coords = Left:1 Top:0 Right:3 Bottom:4\nEnd\n\
        MappedImage Buttons-Right\n Texture = Sign.tga\n Coords = Left:3 Top:0 Right:4 Bottom:4\nEnd\n\
        MappedImage SSUSA\n Texture = Sign.tga\n Coords = Left:2 Top:2 Right:4 Bottom:4\nEnd\n\
        MappedImage America_ScoreScreen\n Texture = Sign.tga\n \
        Coords = Left:0 Top:1 Right:4 Bottom:4\nEnd\n\
        MappedImage SAOptions\n Texture = Sign.tga\n Coords = Left:0 Top:0 Right:2 Bottom:2\nEnd\n\
        MappedImage SAOptionsH\n Texture = Sign.tga\n Coords = Left:2 Top:0 Right:4 Bottom:2\nEnd\n\
        MappedImage InGameUIAmericaBase\n Texture = Sign.tga\n \
        Coords = Left:0 Top:0 Right:4 Bottom:3\nEnd\n\
        MappedImage SAFront\n Texture = Sign.tga\n Coords = Left:0 Top:3 Right:4 Bottom:4\nEnd\n";
}

#[cfg(test)]
mod tests;
