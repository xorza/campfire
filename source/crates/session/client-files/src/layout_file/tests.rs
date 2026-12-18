use campfire_codec::Toml;

use super::*;
use crate::layout_file::window_kind::{
    CheckBox, ComboBox, EntryChars, EntryField, ListBox, RadioButton, ScrollBar, Slider,
    SliderBoxes,
};

fn rect(left: u16, top: u16, right: u16, bottom: u16) -> PixelRect {
    PixelRect::new(left, top, right, bottom).unwrap()
}

fn window(name: Option<&str>, parent: Option<u16>) -> LayoutWindow {
    LayoutWindow {
        name: name.map(|name| DeclaredName::new(name).unwrap()),
        parent,
        rect: rect(0, 0, 10, 10),
        kind: WindowKind::Plain,
        draws: ByState::default(),
        text: None,
        hidden: false,
        disabled: false,
        passes: false,
    }
}

const SIZE: [NonZeroU16; 2] = [NonZeroU16::new(800).unwrap(), NonZeroU16::new(600).unwrap()];

#[test]
fn a_layout_reads_as_it_writes_and_finds_its_windows_by_name() {
    // A root that fills itself and a button of three images under it, its text centered.
    let icon = |left| PanelIcon {
        texture: PackagePath::parse("client/textures/buttons.ktx2").unwrap(),
        rect: rect(left, 0, left + 8, 16),
    };
    let button = LayoutWindow {
        kind: WindowKind::Button,
        draws: ByState {
            enabled: WindowDraw::Bar {
                left: icon(0),
                middle: icon(8),
                right: icon(16),
            },
            hilite: WindowDraw::Image(icon(24)),
            ..ByState::default()
        },
        text: Some(WindowText {
            id: TextId::new("gui-main-menu"),
            size: 20.0,
            align: TextAlign::Left(7),
            shadow_offset: [1, 1],
            colors: ByState {
                enabled: TextColor {
                    color: [255, 255, 255, 255],
                    shadow: [0, 0, 0, 255],
                },
                ..ByState::default()
            },
        }),
        hidden: true,
        disabled: true,
        ..window(Some("button_ok"), Some(0))
    };
    let root = LayoutWindow {
        draws: ByState {
            enabled: WindowDraw::Fill {
                color: [2, 2, 2, 190],
                border: [0; 4],
            },
            ..ByState::default()
        },
        ..window(None, None)
    };
    // A widget of each kind under the root.
    let check_box = LayoutWindow {
        kind: WindowKind::CheckBox(Box::new(CheckBox {
            unchecked: ByState {
                enabled: WindowDraw::Image(icon(32)),
                ..ByState::default()
            },
            checked: ByState {
                enabled: WindowDraw::Image(icon(40)),
                hilite: WindowDraw::Image(icon(48)),
                ..ByState::default()
            },
            inset: 3,
        })),
        ..window(Some("check_box_limit"), Some(0))
    };
    let radio_button = LayoutWindow {
        kind: WindowKind::RadioButton(Box::new(RadioButton {
            group: 7,
            checked: WindowDraw::Image(icon(56)),
        })),
        ..window(Some("radio_official"), Some(0))
    };
    let slider = LayoutWindow {
        kind: WindowKind::Slider(Box::new(Slider {
            least: 15,
            most: 61,
            thumb: [NonZeroU16::new(13).unwrap(), NonZeroU16::new(16).unwrap()],
            page_percent: 20,
            boxes: SliderBoxes {
                filled: icon(64),
                empty: icon(72),
                hilite: Some(icon(80)),
                gap: 2,
            },
        })),
        ..window(Some("slider_speed"), Some(0))
    };
    let entry_field = LayoutWindow {
        kind: WindowKind::EntryField(EntryField {
            most_chars: 12,
            chars: EntryChars::AlphaNumeric,
        }),
        ..window(Some("entry_name"), Some(0))
    };
    let bar = WindowDraw::Bar {
        left: icon(88),
        middle: icon(96),
        right: icon(104),
    };
    let only = |draw: WindowDraw| ByState {
        enabled: draw,
        ..ByState::default()
    };
    let images = |at: u16| ByState {
        enabled: Some(icon(at)),
        hilite: Some(icon(at + 4)),
        ..ByState::default()
    };
    let rows_text = WindowText {
        id: None,
        size: 13.0,
        align: TextAlign::Left(5),
        shadow_offset: [1, 1],
        colors: ByState::default(),
    };
    let list = ListBox {
        selected: only(bar.clone()),
        columns: vec![5, 95],
        rows_top: 4,
        row_gap: 1,
        scroll_bar: Some(ScrollBar {
            width: 21,
            inset: 2,
            button_height: 22,
            thumb_height: 22,
            page_percent: 20,
            up: images(112),
            down: images(120),
            thumb: images(128),
        }),
        follows_end: true,
    };
    let list_box = LayoutWindow {
        kind: WindowKind::ListBox(Box::new(list.clone())),
        text: Some(rows_text.clone()),
        ..window(Some("list_maps"), Some(0))
    };
    let combo_box = LayoutWindow {
        text: Some(rows_text),
        kind: WindowKind::ComboBox(Box::new(ComboBox {
            edit: only(bar),
            button: images(120),
            button_width: 21,
            list: ListBox {
                scroll_bar: None,
                columns: vec![100],
                follows_end: false,
                ..list
            },
            list_draws: only(WindowDraw::Image(icon(136))),
            most_shown: NonZeroU16::new(5).unwrap(),
        })),
        ..window(Some("combo_color"), Some(0))
    };
    let windows = vec![
        root,
        button,
        check_box,
        radio_button,
        slider,
        entry_field,
        list_box,
        combo_box,
    ];
    let layout = LayoutFile::new(SIZE, windows).unwrap();
    let text = Toml::write(&layout);
    assert_eq!(Toml::parse::<LayoutFile>(&text).unwrap(), layout);
    assert_eq!(layout.place_of("button_ok"), Some(1));
    assert_eq!(layout.place_of("button_no"), None);
    let path = LayoutFile::path(&DeclaredName::new("score_screen").unwrap());
    assert_eq!(path.as_str(), "client/layouts/score_screen.toml");
}

#[test]
fn a_layout_refuses_no_window_a_parent_after_its_child_and_a_name_twice() {
    assert_eq!(
        LayoutFile::new(SIZE, Vec::new()),
        Err(LayoutError::NoWindow)
    );
    // The second window names itself, the third a later window, as their parents.
    let windows = |parent| vec![window(None, None), window(None, Some(parent))];
    assert!(LayoutFile::new(SIZE, windows(0)).is_ok());
    assert_eq!(
        LayoutFile::new(SIZE, windows(1)),
        Err(LayoutError::ParentAfter(1))
    );
    let named = |name| window(Some(name), Some(0));
    let twice = vec![window(None, None), named("a"), named("b"), named("a")];
    assert_eq!(
        LayoutFile::new(SIZE, twice),
        Err(LayoutError::Twice(DeclaredName::new("a").unwrap()))
    );
    // A text of no size, or of none that is finite.
    for size in [0.0, f32::NAN] {
        let text = WindowText {
            id: None,
            size,
            align: TextAlign::Centered,
            shadow_offset: [0; 2],
            colors: ByState::default(),
        };
        let texted = LayoutWindow {
            text: Some(text),
            ..window(None, Some(0))
        };
        assert_eq!(
            LayoutFile::new(SIZE, vec![window(None, None), texted]),
            Err(LayoutError::TextSize(1))
        );
    }
    // A slider whose least value is not below its most, or that pages none or past all.
    let slider = |least, most, page_percent| LayoutWindow {
        kind: WindowKind::Slider(Box::new(Slider {
            least,
            most,
            thumb: [NonZeroU16::new(13).unwrap(), NonZeroU16::new(16).unwrap()],
            page_percent,
            boxes: SliderBoxes {
                filled: PanelIcon {
                    texture: PackagePath::parse("client/textures/boxes.ktx2").unwrap(),
                    rect: rect(0, 0, 8, 8),
                },
                empty: PanelIcon {
                    texture: PackagePath::parse("client/textures/boxes.ktx2").unwrap(),
                    rect: rect(8, 0, 16, 8),
                },
                hilite: None,
                gap: 2,
            },
        })),
        ..window(None, Some(0))
    };
    let sliders = |least, most, page| vec![window(None, None), slider(least, most, page)];
    assert!(LayoutFile::new(SIZE, sliders(-1, 0, 20)).is_ok());
    for page in [1, 100] {
        assert!(LayoutFile::new(SIZE, sliders(3, 4, page)).is_ok());
    }
    for (least, most) in [(4, 4), (5, 4)] {
        assert_eq!(
            LayoutFile::new(SIZE, sliders(least, most, 20)),
            Err(LayoutError::SliderRange(1))
        );
    }
    for page in [0, 101] {
        assert_eq!(
            LayoutFile::new(SIZE, sliders(3, 4, page)),
            Err(LayoutError::Page(1))
        );
    }
    // A list of no column, of a column of no width, or of columns past its width; or whose scroll
    // bar pages none or past all, as a combo box's list.
    let list = |columns: Vec<u8>, page_percent| ListBox {
        selected: ByState::default(),
        columns,
        rows_top: 4,
        row_gap: 1,
        scroll_bar: Some(ScrollBar {
            width: 21,
            inset: 2,
            button_height: 22,
            thumb_height: 22,
            page_percent,
            up: ByState::default(),
            down: ByState::default(),
            thumb: ByState::default(),
        }),
        follows_end: false,
    };
    let text = WindowText {
        id: None,
        size: 13.0,
        align: TextAlign::Left(5),
        shadow_offset: [1, 1],
        colors: ByState::default(),
    };
    let lists = |list: ListBox| {
        let combo = ComboBox {
            edit: ByState::default(),
            button: ByState::default(),
            button_width: 21,
            list: list.clone(),
            list_draws: ByState::default(),
            most_shown: NonZeroU16::new(5).unwrap(),
        };
        [
            WindowKind::ListBox(Box::new(list)),
            WindowKind::ComboBox(Box::new(combo)),
        ]
        .map(|kind| {
            let placed = LayoutWindow {
                kind,
                text: Some(text.clone()),
                ..window(None, Some(0))
            };
            LayoutFile::new(SIZE, vec![window(None, None), placed])
        })
    };
    for page in [1, 100] {
        assert!(lists(list(vec![40, 60], page)).iter().all(Result::is_ok));
    }
    for columns in [vec![], vec![0, 100], vec![50, 51]] {
        assert_eq!(
            lists(list(columns, 20)),
            [Err(LayoutError::Columns(1)), Err(LayoutError::Columns(1))]
        );
    }
    for page in [0, 101] {
        assert_eq!(
            lists(list(vec![100], page)),
            [Err(LayoutError::Page(1)), Err(LayoutError::Page(1))]
        );
    }
    // A list of no text, whose size its rows take.
    let textless = LayoutWindow {
        kind: WindowKind::ListBox(Box::new(list(vec![100], 20))),
        ..window(None, Some(0))
    };
    assert_eq!(
        LayoutFile::new(SIZE, vec![window(None, None), textless]),
        Err(LayoutError::ListText(1))
    );
    // Unnamed windows are no twice.
    assert!(LayoutFile::new(SIZE, vec![window(None, None), window(None, None)]).is_ok());
    // A file the check refuses fails to read.
    let text = "size = [800, 600]\nwindows = []\n";
    assert!(Toml::parse::<LayoutFile>(text).is_err());
}

#[test]
fn an_entry_field_takes_the_characters_of_its_set() {
    let chars = ['a', 'Z', '7', ' ', '_', 'é'];
    let taken =
        |set: EntryChars| -> String { chars.into_iter().filter(|&c| set.takes(c)).collect() };
    assert_eq!(taken(EntryChars::Any), "aZ7 _é");
    assert_eq!(taken(EntryChars::Ascii), "aZ7 _");
    assert_eq!(taken(EntryChars::AlphaNumeric), "aZ7");
    assert_eq!(taken(EntryChars::Digits), "7");
}
