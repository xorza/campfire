use super::*;
use crate::zero_hour::format::wnd::wnd_file::WndFile;
use crate::zero_hour::format::wnd::wnd_file::samples::{self, banner, score_screen};
use crate::zero_hour::samples::text_id;
use crate::zero_hour::stages::layout_import::samples::{Sources, causes, sign};

fn layout(text: &str) -> ArchiveLayout {
    ArchiveLayout {
        path: ArchivePath::of("window\\menus\\scorescreen.wnd"),
        file: WndFile::read(text.as_bytes()).unwrap(),
    }
}

#[test]
fn a_layout_converts_its_windows_images_and_texts_and_drops_what_the_client_does_not_draw() {
    let sources = Sources::new();
    let (mut panel, mut losses) = (PanelImport::default(), LossLog::default());
    let (converted, texts) = {
        let mut import = sources.import(&mut panel, &mut losses);
        let converted = import.layout(&layout(&score_screen())).unwrap();
        (converted, import.texts)
    };
    assert_eq!(converted.size().map(NonZeroU16::get), [800, 600]);
    // The chat's list box and the window it holds are dropped; every other window is the root's
    // child, in the file's order.
    let windows = converted.windows();
    let names: Vec<&str> = (windows.iter())
        .map(|window| window.name.as_ref().map_or("", DeclaredName::as_str))
        .collect();
    assert_eq!(
        names,
        [
            "parent_score_screen",
            "static_text_units_built",
            "button_ok",
            "button_buddy",
            "static_text_player0",
            "static_text_units_built0",
            "static_text_units_lost0",
            "static_text_units_destroyed0",
            "static_text_buildings_built0",
            "static_text_buildings_lost0",
            "static_text_buildings_destroyed0",
            "static_text_resources0",
            "static_text_observer0",
            "game_window_winner0",
        ]
    );
    assert_eq!(windows[0].parent, None);
    assert!(windows[1..].iter().all(|window| window.parent == Some(0)));
    let kinds: Vec<WindowKind> = windows.iter().map(|window| window.kind.clone()).collect();
    let mut buttons = vec![WindowKind::Plain; windows.len()];
    buttons[2] = WindowKind::Button;
    buttons[3] = WindowKind::Button;
    assert_eq!(kinds, buttons);
    // The root names an image no file maps and draws nothing; the winner's mark names none, and
    // no loss is written of it.
    assert_eq!(windows[0].draws, ByState::default());
    assert_eq!(windows[13].draws, ByState::default());
    assert_eq!(windows[0].rect, PixelRect::new(0, 0, 800, 600).unwrap());
    // The heading's text by its label, centered; a font of 10 points is 10 × 96 / 72 pixels.
    let shadowed = |color, shadow| TextColor { color, shadow };
    let heading = WindowText {
        id: TextId::new("label-gui-unitsbuilt"),
        size: 40.0 / 3.0,
        align: TextAlign::Centered,
        shadow_offset: [1, 1],
        colors: ByState {
            enabled: shadowed([254, 254, 254, 255], [0, 0, 0, 255]),
            disabled: shadowed([1, 1, 1, 255], [2, 2, 2, 255]),
            hilite: shadowed([3, 3, 3, 255], [4, 4, 4, 255]),
        },
    };
    assert_eq!(windows[1].text, Some(heading));
    assert_eq!(windows[1].draws, ByState::default());
    assert_eq!(windows[1].rect, PixelRect::new(184, 33, 258, 65).unwrap());
    // The leave button's three images when enabled, none when highlighted, as one of them is
    // mapped by no file, and none when disabled, which names none; its text centered.
    assert_eq!(
        windows[2].draws,
        ByState {
            enabled: WindowDraw::Bar {
                left: sign(0, 0, 1, 4),
                middle: sign(1, 0, 3, 4),
                right: sign(3, 0, 4, 4),
            },
            ..ByState::default()
        }
    );
    let leave = windows[2].text.as_ref().unwrap();
    assert_eq!(leave.id, TextId::new("label-gui-mainmenu"));
    assert_eq!(leave.align, TextAlign::Centered);
    // The buddies' button fills its color inside its border, and its label is the table's none.
    assert_eq!(
        windows[3].draws.enabled,
        WindowDraw::Fill {
            color: [1, 2, 3, 255],
            border: [4, 5, 6, 255],
        }
    );
    assert_eq!(windows[3].text.as_ref().unwrap().id, None);
    // A static text not centered stands past the left margin; the plain windows show no text.
    let player = windows[4].text.as_ref().unwrap();
    assert_eq!(
        (player.id.as_ref(), player.align),
        (None, TextAlign::Left(7))
    );
    assert_eq!(
        (windows[0].text.as_ref(), windows[13].text.as_ref()),
        (None, None)
    );
    assert!(
        windows
            .iter()
            .all(|window| !window.hidden && !window.disabled)
    );
    assert_eq!(
        texts,
        ModeTexts::from([
            (
                text_id("label-gui-mainmenu"),
                TextPattern::from("Main Menu")
            ),
            (
                text_id("label-gui-unitsbuilt"),
                TextPattern::from("Units Built")
            ),
        ])
    );
    // The sign's texture is among the panel's.
    assert_eq!(
        panel.textures,
        [ArchivePath::of("art\\textures\\sign.tga")].into()
    );
    let lost = |name: &str, cause| (format!("ScoreScreen.wnd:{name}"), cause);
    let mut expected = vec![
        lost("ParentScoreScreen", WindowDropCause::NoImage),
        lost("ButtonOk", WindowDropCause::NoImage),
        lost("ButtonBuddy", WindowDropCause::Label),
        lost("ListboxChatWindowScoreScreen", WindowDropCause::Data),
        lost("StaticTextPlayer0", WindowDropCause::Label),
    ];
    for cell in [
        "UnitsBuilt",
        "UnitsLost",
        "UnitsDestroyed",
        "BuildingsBuilt",
        "BuildingsLost",
        "BuildingsDestroyed",
        "Resources",
    ] {
        expected.push(lost(&format!("StaticText{cell}0"), WindowDropCause::Label));
    }
    expected.push(lost("StaticTextObserver0", WindowDropCause::Label));
    assert_eq!(causes(losses), expected);
}

#[test]
fn a_banner_fills_its_root_and_draws_its_picture_and_a_window_of_no_rect_drops() {
    let sources = Sources::new();
    let (mut panel, mut losses) = (PanelImport::default(), LossLog::default());
    let mut import = sources.import(&mut panel, &mut losses);
    let converted = import
        .layout(&layout(&banner("Victorious", "Victorious")))
        .unwrap();
    let windows = converted.windows();
    assert_eq!(windows.len(), 2);
    assert_eq!(windows[0].name, None);
    assert_eq!(
        windows[0].draws.enabled,
        WindowDraw::Fill {
            color: [47, 55, 168, 255],
            border: [47, 55, 168, 255],
        }
    );
    assert_eq!(windows[1].name, DeclaredName::new("victorious"));
    assert_eq!(
        windows[1].draws.enabled,
        WindowDraw::Image(sign(0, 0, 4, 2))
    );
    assert_eq!(windows[1].rect, PixelRect::new(99, 123, 699, 342).unwrap());
    // A window see-through draws nothing, as one of `W3DNoDraw` does; one of no pixel across
    // drops with its children; one of a font of no size shows no text; a name no declared name
    // spells leaves it unnamed.
    let window = |name: &str, rect: [i32; 4], status: &str, fields: &str, children: &[String]| {
        samples::window(
            "STATICTEXT",
            &format!("Odd.wnd:{name}"),
            rect,
            status,
            fields,
            children,
        )
    };
    let fill = "  ENABLEDDRAWDATA = IMAGE: NoImage, COLOR: 1 1 1 255, BORDERCOLOR: 1 1 1 255;\n";
    let flat = window(
        "Flat",
        [5, 5, 5, 9],
        "ENABLED",
        "",
        &[window("Under", [0, 0, 1, 1], "ENABLED", "", &[])],
    );
    let odd = window(
        "Root",
        [0, 0, 10, 10],
        "ENABLED+SEE_THRU+HIDDEN",
        fill,
        &[
            flat,
            window(
                "9Lives",
                [0, 0, 1, 1],
                "",
                "  FONT = NAME: \"A\", SIZE: 0, BOLD: 0;\n",
                &[],
            ),
            window(
                "Blank",
                [0, 0, 2, 2],
                "ENABLED",
                &format!("  DRAWCALLBACK = \"W3DNoDraw\";\n{fill}"),
                &[],
            ),
            window("Filled", [0, 0, 2, 2], "ENABLED", fill, &[]),
        ],
    );
    let converted = import.layout(&layout(&odd)).unwrap();
    drop(import);
    let windows = converted.windows();
    assert_eq!(windows.len(), 4);
    assert_eq!(windows[0].draws, ByState::default());
    assert_eq!(windows[2].draws, ByState::default());
    assert_ne!(windows[3].draws, ByState::default());
    assert!(windows[0].hidden);
    assert_eq!(
        (windows[1].name.as_ref(), windows[1].text.as_ref()),
        (None, None)
    );
    assert!(windows[1].disabled);
    assert_eq!(
        causes(losses),
        [
            ("Odd.wnd:Flat".to_owned(), WindowDropCause::Rect),
            ("Odd.wnd:9Lives".to_owned(), WindowDropCause::Name),
            ("Odd.wnd:9Lives".to_owned(), WindowDropCause::Font),
        ]
    );
}

#[test]
fn a_layouts_widgets_convert_their_looks_and_data_and_drop_what_the_client_does_not_hold() {
    let sources = Sources::new();
    let (mut panel, mut losses) = (PanelImport::default(), LossLog::default());
    let mut import = sources.import(&mut panel, &mut losses);
    let widget = |kind: &str, name: &str, rect: [i32; 4], status: &str, fields: &str| {
        samples::window(kind, &format!("Menu.wnd:{name}"), rect, status, fields, &[])
    };
    let image = "ENABLED+IMAGE";
    let bar = [
        (0, "Buttons-Left"),
        (1, "Buttons-Middle"),
        (2, "Buttons-Right"),
    ];
    let check = format!(
        "{}{}",
        samples::draws("ENABLED", &[(1, "Victorious"), (2, "Defeat")]),
        samples::draws("HILITE", &[(2, "SSUSA")])
    );
    let radio = |group: i32| {
        let checked = [
            (3, "Buttons-Left"),
            (4, "Buttons-Middle"),
            (5, "Buttons-Right"),
        ];
        format!(
            "  RADIOBUTTONDATA = GROUP: {group};\n{}{}",
            samples::draws("ENABLED", &bar),
            samples::draws("HILITE", &checked)
        )
    };
    let slider = |least: i32, most: i32| {
        format!(
            "  SLIDERDATA = MINVALUE: {least}, MAXVALUE: {most};\n{}{}",
            samples::draws("DISABLED", &[(0, "Victorious"), (1, "Defeat")]),
            samples::draws("HILITE", &[(0, "SSUSA")])
        )
    };
    let entry = format!(
        "  TEXT = \"Entry\";\n  TEXTENTRYDATA = MAXLEN: 12, SECRETTEXT: 1, NUMERICALONLY: 0, ALPHANUMERICALONLY: 1, \
         ASCIIONLY: 1;\n{}",
        samples::draws(
            "ENABLED",
            &[
                (0, "Buttons-Left"),
                (1, "Buttons-Right"),
                (2, "Buttons-Middle")
            ]
        )
    );
    let children = [
        widget("CHECKBOX", "CheckLimit", [10, 10, 110, 30], image, &check),
        widget(
            "RADIOBUTTON",
            "RadioOfficial",
            [10, 40, 110, 60],
            image,
            &radio(2),
        ),
        widget(
            "RADIOBUTTON",
            "RadioBad",
            [10, 40, 110, 60],
            image,
            &radio(-1),
        ),
        widget(
            "HORZSLIDER",
            "SliderSpeed",
            [10, 70, 100, 97],
            image,
            &slider(15, 61),
        ),
        widget(
            "HORZSLIDER",
            "SliderFlat",
            [10, 70, 100, 97],
            image,
            &slider(5, 5),
        ),
        widget(
            "ENTRYFIELD",
            "EntryName",
            [10, 100, 150, 124],
            image,
            &entry,
        ),
        widget(
            "CHECKBOX",
            "CheckPlain",
            [10, 10, 110, 30],
            "ENABLED",
            &check,
        ),
        widget("COMBOBOX", "ComboBoxColor", [10, 10, 110, 30], image, ""),
    ];
    let root = samples::window(
        "USER",
        "Menu.wnd:",
        [0, 0, 800, 600],
        "ENABLED",
        "",
        &children,
    );
    let converted = import.layout(&layout(&root)).unwrap();
    drop(import);
    let windows = converted.windows();
    let named = |name: &str| {
        let place = converted.place_of(name).unwrap();
        &windows[place]
    };
    assert_eq!(windows.len(), 5);
    let image = |left, top, right, bottom| WindowDraw::Image(sign(left, top, right, bottom));
    let [left, middle, right] = [sign(0, 0, 1, 4), sign(1, 0, 3, 4), sign(3, 0, 4, 4)];
    let full_bar = WindowDraw::Bar {
        left,
        middle,
        right,
    };
    // A check box draws no look of its own, its box each state's second and third images, its
    // text past its box, the window's 20 pixels high.
    let check_limit = named("check_limit");
    assert_eq!(check_limit.draws, ByState::default());
    assert_eq!(
        check_limit.kind,
        WindowKind::CheckBox(Box::new(CheckBox {
            unchecked: ByState {
                enabled: image(0, 0, 4, 2),
                ..ByState::default()
            },
            checked: ByState {
                enabled: image(0, 2, 4, 4),
                hilite: image(2, 2, 4, 4),
                ..ByState::default()
            },
            inset: 3,
        }))
    );
    let align = |window: &LayoutWindow| window.text.as_ref().map(|text| text.align);
    assert_eq!(align(check_limit), Some(TextAlign::Left(20)));
    // A radio button draws its bar of the first three, checked of the highlight's next three.
    let radio_official = named("radio_official");
    assert_eq!(radio_official.draws.enabled, full_bar);
    assert_eq!(radio_official.draws.hilite, WindowDraw::None);
    assert_eq!(
        radio_official.kind,
        WindowKind::RadioButton(Box::new(RadioButton {
            group: 2,
            checked: full_bar.clone(),
        }))
    );
    assert_eq!(align(radio_official), Some(TextAlign::Centered));
    // A slider's boxes are the disabled state's two images and the highlight's first.
    let slider_speed = named("slider_speed");
    assert_eq!(slider_speed.draws, ByState::default());
    assert_eq!(
        slider_speed.kind,
        WindowKind::Slider(Box::new(Slider {
            least: 15,
            most: 61,
            thumb: [NonZeroU16::new(13).unwrap(), NonZeroU16::new(16).unwrap()],
            page_percent: 20,
            boxes: SliderBoxes {
                filled: sign(0, 0, 4, 2),
                empty: sign(0, 2, 4, 4),
                hilite: Some(sign(2, 2, 4, 4)),
                gap: 2,
            },
        }))
    );
    assert_eq!(align(slider_speed), None);
    // An entry field's bar is its first, third and second images; letters and digits come
    // before ASCII; its text stands past its margin.
    let entry_name = named("entry_name");
    assert_eq!(entry_name.draws.enabled, full_bar);
    assert_eq!(
        entry_name.kind,
        WindowKind::EntryField(EntryField {
            most_chars: 12,
            chars: EntryChars::AlphaNumeric,
        })
    );
    assert_eq!(align(entry_name), Some(TextAlign::Left(5)));
    // Its label, its starting text, is no string's, and no loss.
    assert_eq!(entry_name.text.as_ref().unwrap().id, None);
    assert_eq!(
        causes(losses),
        [
            ("Menu.wnd:RadioBad".to_owned(), WindowDropCause::Data),
            ("Menu.wnd:SliderFlat".to_owned(), WindowDropCause::Data),
            ("Menu.wnd:EntryName".to_owned(), WindowDropCause::Secret),
            ("Menu.wnd:CheckPlain".to_owned(), WindowDropCause::Colors),
            ("Menu.wnd:ComboBoxColor".to_owned(), WindowDropCause::Data),
        ]
    );
}

#[test]
fn a_layouts_lists_convert_their_parts_looks_and_drop_what_the_client_does_not_hold() {
    let sources = Sources::new();
    let (mut panel, mut losses) = (PanelImport::default(), LossLog::default());
    let mut import = sources.import(&mut panel, &mut losses);
    let window = |kind: &str, name: &str, status: &str, fields: &str| {
        let rect = [204, 144, 602, 297];
        samples::window(kind, &format!("Menu.wnd:{name}"), rect, status, fields, &[])
    };
    let selected = [
        (1, "Buttons-Left"),
        (2, "Buttons-Right"),
        (3, "Buttons-Middle"),
        (4, "Victorious"),
    ];
    let scroll = format!(
        "{}{}{}",
        samples::draws("LISTBOXENABLEDUPBUTTON", &[(0, "Victorious")]),
        samples::draws("LISTBOXHILITEDOWNBUTTON", &[(0, "Defeat")]),
        samples::draws("SLIDERTHUMBENABLED", &[(0, "SSUSA")]),
    );
    let list = |data: &str, extra: &str| {
        format!(
            "  LISTBOXDATA = LENGTH: 300, AUTOSCROLL: 0, SCROLLIFATEND: 1, AUTOPURGE: 0, \
             SCROLLBAR: 1, {data}, FORCESELECT: 1;\n{}{}{scroll}{extra}",
            samples::draws("ENABLED", &selected),
            samples::draws("HILITE", &selected[..3]),
        )
    };
    let columns = "MULTISELECT: 0, COLUMNS: 2, COLUMNSWIDTH: 5, COLUMNSWIDTH: 95";
    let combo = |data: &str| {
        format!(
            "  COMBOBOXDATA = {data}, ASCIIONLY: 0, LETTERSANDNUMBERS: 0;\n\
             {}{}{}{scroll}",
            samples::draws(
                "COMBOBOXEDITBOXENABLED",
                &[
                    (0, "Buttons-Left"),
                    (1, "Buttons-Right"),
                    (2, "Buttons-Middle")
                ]
            ),
            samples::draws("COMBOBOXDROPDOWNBUTTONENABLED", &[(0, "Victorious")]),
            samples::draws(
                "COMBOBOXLISTBOXENABLED",
                &[
                    (0, "Defeat"),
                    selected[0],
                    selected[1],
                    selected[2],
                    selected[3]
                ]
            ),
        )
    };
    let data = |editable: u8, most_shown: i32| {
        format!("ISEDITABLE: {editable}, MAXCHARS: 16, MAXDISPLAY: {most_shown}")
    };
    let image = "ENABLED+IMAGE";
    let children = [
        window("SCROLLLISTBOX", "ListMaps", "ENABLED", &list(columns, "")),
        window(
            "SCROLLLISTBOX",
            "ListMulti",
            "ENABLED",
            &list("MULTISELECT: 1, COLUMNS: 1", ""),
        ),
        window(
            "SCROLLLISTBOX",
            "ListTrack",
            "ENABLED",
            &list(
                columns,
                &samples::draws("LISTBOXDISABLEDSLIDER", &[(0, "SSUSA")]),
            ),
        ),
        window(
            "SCROLLLISTBOX",
            "ListWide",
            "ENABLED",
            &list(
                "MULTISELECT: 0, COLUMNS: 2, COLUMNSWIDTH: 60, COLUMNSWIDTH: 50",
                "",
            ),
        ),
        window(
            "SCROLLLISTBOX",
            "ListTitled",
            "ENABLED",
            &list(columns, "  TEXT = \"GUI:Buddies\";\n"),
        ),
        window("COMBOBOX", "ComboColor", image, &combo(&data(0, 5))),
        window("COMBOBOX", "ComboEdit", image, &combo(&data(1, 5))),
        window("COMBOBOX", "ComboFlat", "ENABLED", &combo(&data(0, 5))),
        window("COMBOBOX", "ComboNone", image, &combo(&data(0, 0))),
    ];
    let root = samples::window(
        "USER",
        "Menu.wnd:",
        [0, 0, 800, 600],
        "ENABLED",
        "",
        &children,
    );
    let converted = import.layout(&layout(&root)).unwrap();
    drop(import);
    let windows = converted.windows();
    assert_eq!(windows.len(), 3);
    let named = |name: &str| &windows[converted.place_of(name).unwrap()];
    let [left, middle, right] = [sign(0, 0, 1, 4), sign(1, 0, 3, 4), sign(3, 0, 4, 4)];
    let full_bar = WindowDraw::Bar {
        left,
        middle,
        right,
    };
    // The selected row draws the bar of a state's second, fourth and third images, none in a
    // state of no fifth; the scroll bar's parts each a state's first image.
    let scroll_bar = ScrollBar {
        width: 21,
        inset: 2,
        button_height: 22,
        thumb_height: 22,
        page_percent: 20,
        up: ByState {
            enabled: Some(sign(0, 0, 4, 2)),
            ..ByState::default()
        },
        down: ByState {
            hilite: Some(sign(0, 2, 4, 4)),
            ..ByState::default()
        },
        thumb: ByState {
            enabled: Some(sign(2, 2, 4, 4)),
            ..ByState::default()
        },
    };
    let rows = |columns: Vec<u8>| ListBox {
        selected: ByState {
            enabled: full_bar.clone(),
            ..ByState::default()
        },
        columns,
        rows_top: 4,
        row_gap: 1,
        scroll_bar: Some(scroll_bar.clone()),
        follows_end: true,
    };
    let list_maps = named("list_maps");
    assert_eq!(
        list_maps.kind,
        WindowKind::ListBox(Box::new(rows(vec![5, 95])))
    );
    assert_eq!(list_maps.draws, ByState::default());
    let align = |window: &LayoutWindow| window.text.as_ref().map(|text| text.align);
    assert_eq!(align(list_maps), Some(TextAlign::Left(5)));
    // A combo box's edit box draws an entry field's bar, its button and its list's look their
    // first images, its list one column.
    let combo_color = named("combo_color");
    assert_eq!(
        combo_color.kind,
        WindowKind::ComboBox(Box::new(ComboBox {
            edit: ByState {
                enabled: full_bar.clone(),
                ..ByState::default()
            },
            button: ByState {
                enabled: Some(sign(0, 0, 4, 2)),
                ..ByState::default()
            },
            button_width: 21,
            list: ListBox {
                follows_end: false,
                ..rows(vec![100])
            },
            list_draws: ByState {
                enabled: WindowDraw::Image(sign(0, 2, 4, 4)),
                ..ByState::default()
            },
            most_shown: NonZeroU16::new(5).unwrap(),
        }))
    );
    assert_eq!(align(combo_color), Some(TextAlign::Left(5)));
    assert_eq!(
        causes(losses),
        [
            ("Menu.wnd:ListMulti".to_owned(), WindowDropCause::Data),
            ("Menu.wnd:ListTrack".to_owned(), WindowDropCause::Data),
            ("Menu.wnd:ListWide".to_owned(), WindowDropCause::Data),
            ("Menu.wnd:ListTitled".to_owned(), WindowDropCause::Data),
            ("Menu.wnd:ComboEdit".to_owned(), WindowDropCause::Data),
            ("Menu.wnd:ComboFlat".to_owned(), WindowDropCause::Colors),
            ("Menu.wnd:ComboNone".to_owned(), WindowDropCause::Data),
        ]
    );
}

#[test]
fn a_window_s_name_is_its_own_in_snake_case() {
    for (own, snake) in [
        ("ButtonOk", "button_ok"),
        ("StaticTextPlayer0", "static_text_player0"),
        ("GameWindowWinner10", "game_window_winner10"),
        ("Buttons-Left", "buttons_left"),
        ("ABC", "abc"),
        ("aB", "a_b"),
    ] {
        assert_eq!(snake_case(own), snake, "{own}");
    }
    assert_eq!(window_name("9Lives"), None);
}
