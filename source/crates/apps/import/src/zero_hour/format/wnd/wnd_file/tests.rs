use super::*;

/// A layout of a root, which fills itself, and its children: a button of three images, its text
/// labeled, a text centered and hidden, a radio button, a slider and an entry field, each of its
/// data; then a list box of two columns and its scroll bar's looks, and a combo box and its
/// parts' looks, each a root.
const LAYOUT: &str = r#"FILE_VERSION = 2;
STARTLAYOUTBLOCK
  LAYOUTINIT = [None];
  WINDOW = NotAWindow;
ENDLAYOUTBLOCK
WINDOW
  WINDOWTYPE = USER;
  SCREENRECT = UPPERLEFT: 96 120,
               BOTTOMRIGHT: 702 345,
               CREATIONRESOLUTION: 800 600;
  NAME = "Victorious.wnd:";
  STATUS = ENABLED;
  FONT = NAME: "Times New Roman", SIZE: 14, BOLD: 0;
  ENABLEDDRAWDATA = IMAGE: NoImage, COLOR: 47 55 168 255, BORDERCOLOR: 2 2 2 0,
                    IMAGE: NoImage, COLOR: 255 255 255 0, BORDERCOLOR: 255 255 255 0;
  CHILD
  WINDOW
    WINDOWTYPE = PUSHBUTTON;
    SCREENRECT = UPPERLEFT: 620 552,
                 BOTTOMRIGHT: 748 588,
                 CREATIONRESOLUTION: 800 600;
    NAME = "ScoreScreen.wnd:ButtonOk";
    STATUS = ENABLED+IMAGE;
    FONT = NAME: "Generals", SIZE: 15, BOLD: 0;
    TEXT = "GUI:MainMenu";
    TEXTCOLOR = ENABLED:  255 255 255 255, ENABLEDBORDER:  0 0 0 255,
                DISABLED: 62 64 92 255, DISABLEDBORDER: 31 32 47 255,
                HILITE:   186 255 12 255, HILITEBORDER:   0 2 0 255;
    ENABLEDDRAWDATA = IMAGE: Buttons-Left, COLOR: 255 0 0 255, BORDERCOLOR: 255 128 128 255,
                      IMAGE: Buttons-Middle, COLOR: 255 255 255 0, BORDERCOLOR: 255 255 255 0;
  END
  CHILD
  WINDOW
    WINDOWTYPE = STATICTEXT;
    SCREENRECT = UPPERLEFT: 63 34,
                 BOTTOMRIGHT: 187 64,
                 CREATIONRESOLUTION: 800 600;
    NAME = "ScoreScreen.wnd:StaticTextPlayer0";
    STATUS = ENABLED+HIDDEN+SEE_THRU+NOINPUT;
    FONT = NAME: "Arial", SIZE: 10, BOLD: 0;
    TEXT = "";
    STATICTEXTDATA = CENTERED: 1;
  END
  CHILD
  WINDOW
    WINDOWTYPE = RADIOBUTTON;
    SCREENRECT = UPPERLEFT: 0 0,
                 BOTTOMRIGHT: 10 10,
                 CREATIONRESOLUTION: 800 600;
    RADIOBUTTONDATA = GROUP: 3;
  END
  CHILD
  WINDOW
    WINDOWTYPE = HORZSLIDER;
    SCREENRECT = UPPERLEFT: 0 0,
                 BOTTOMRIGHT: 10 10,
                 CREATIONRESOLUTION: 800 600;
    SLIDERDATA = MINVALUE: -15,
                 MAXVALUE: 61;
  END
  CHILD
  WINDOW
    WINDOWTYPE = ENTRYFIELD;
    SCREENRECT = UPPERLEFT: 0 0,
                 BOTTOMRIGHT: 10 10,
                 CREATIONRESOLUTION: 800 600;
    TEXTENTRYDATA = MAXLEN: 12,
                    SECRETTEXT: 1,
                    NUMERICALONLY: 0,
                    ALPHANUMERICALONLY: 1,
                    ASCIIONLY: 0;
  END
  ENDALLCHILDREN
END
WINDOW
  WINDOWTYPE = SCROLLLISTBOX;
  SCREENRECT = UPPERLEFT: 0 0,
               BOTTOMRIGHT: 10 10,
               CREATIONRESOLUTION: 800 600;
  NAME = "ScoreScreen.wnd:List";
  STATUS = ENABLED;
  LISTBOXDATA = LENGTH: 300, AUTOSCROLL: 0, SCROLLIFATEND: 1, AUTOPURGE: 0, SCROLLBAR: 1,
                MULTISELECT: 0, COLUMNS: 2, COLUMNSWIDTH: 5, COLUMNSWIDTH: 95, FORCESELECT: 1;
  LISTBOXENABLEDUPBUTTONDRAWDATA = IMAGE: Up, COLOR: 0 0 0 0, BORDERCOLOR: 0 0 0 0;
  LISTBOXHILITEDOWNBUTTONDRAWDATA = IMAGE: DownLit, COLOR: 0 0 0 0, BORDERCOLOR: 0 0 0 0;
  LISTBOXDISABLEDSLIDERDRAWDATA = IMAGE: Track, COLOR: 0 0 0 0, BORDERCOLOR: 0 0 0 0;
  SLIDERTHUMBHILITEDRAWDATA = IMAGE: ThumbLit, COLOR: 0 0 0 0, BORDERCOLOR: 0 0 0 0;
END
WINDOW
  WINDOWTYPE = COMBOBOX;
  SCREENRECT = UPPERLEFT: 0 0,
               BOTTOMRIGHT: 10 10,
               CREATIONRESOLUTION: 800 600;
  NAME = "ScoreScreen.wnd:Combo";
  COMBOBOXDATA = ISEDITABLE: 0, MAXCHARS: 16, MAXDISPLAY: 9, ASCIIONLY: 1, LETTERSANDNUMBERS: 0;
  COMBOBOXDROPDOWNBUTTONENABLEDDRAWDATA = IMAGE: Drop, COLOR: 0 0 0 0, BORDERCOLOR: 0 0 0 0;
  COMBOBOXEDITBOXDISABLEDDRAWDATA = IMAGE: EditOff, COLOR: 0 0 0 0, BORDERCOLOR: 0 0 0 0;
  COMBOBOXLISTBOXHILITEDRAWDATA = IMAGE: Black, COLOR: 0 0 0 0, BORDERCOLOR: 0 0 0 0,
                                  IMAGE: RowLeft, COLOR: 0 0 0 0, BORDERCOLOR: 0 0 0 0;
END
"#;

#[test]
fn a_layout_reads_its_windows_after_their_parents_with_their_fields() {
    let file = WndFile::read(LAYOUT.as_bytes()).unwrap();
    assert_eq!(file.size, [800, 600]);
    let parents: Vec<_> = file.windows.iter().map(|window| window.parent).collect();
    let under_root = Some(0);
    assert_eq!(
        parents,
        [
            None, under_root, under_root, under_root, under_root, under_root, None, None
        ]
    );
    let kinds: Vec<_> = file.windows.iter().map(|window| window.kind).collect();
    assert_eq!(
        kinds,
        [
            WndKind::User,
            WndKind::PushButton,
            WndKind::StaticText,
            WndKind::RadioButton,
            WndKind::HorzSlider,
            WndKind::EntryField,
            WndKind::ScrollListBox,
            WndKind::ComboBox
        ]
    );
    let [root, button, text, .., list, combo] = &*file.windows else {
        panic!("eight windows");
    };
    let data: Vec<_> = (file.windows.iter())
        .map(|window| window.data.clone())
        .collect();
    assert_eq!(
        data,
        [
            None,
            None,
            None,
            Some(WndData::Radio { group: 3 }),
            Some(WndData::Slider {
                least: -15,
                most: 61
            }),
            Some(WndData::Entry(WndEntry {
                most_chars: 12,
                secret: true,
                digits: false,
                alpha_numeric: true,
                ascii: false,
            })),
            Some(WndData::List(WndList {
                scroll_bar: true,
                multi_select: false,
                scroll_if_at_end: true,
                column_percents: vec![5, 95],
            })),
            Some(WndData::Combo(WndCombo {
                editable: false,
                most_shown: 9,
            }))
        ]
    );
    // Each part's draw data goes to its part and state, and no other.
    let named = |draws: &[WndDraw]| -> Vec<Option<String>> {
        draws.iter().map(|draw| draw.image.clone()).collect()
    };
    let parts = &list.parts;
    assert_eq!(named(&parts.up.enabled), [Some("Up".to_owned())]);
    assert_eq!(named(&parts.down.hilite), [Some("DownLit".to_owned())]);
    assert_eq!(named(&parts.track.disabled), [Some("Track".to_owned())]);
    assert_eq!(named(&parts.thumb.hilite), [Some("ThumbLit".to_owned())]);
    let filled = |states: &WndStates<Vec<WndDraw>>| {
        [&states.enabled, &states.disabled, &states.hilite]
            .iter()
            .filter(|draws| !draws.is_empty())
            .count()
    };
    let counts = |parts: &WndParts| {
        [
            &parts.up,
            &parts.down,
            &parts.track,
            &parts.thumb,
            &parts.drop_down,
            &parts.edit_box,
            &parts.list,
        ]
        .map(filled)
    };
    assert_eq!(counts(parts), [1, 1, 1, 1, 0, 0, 0]);
    assert_eq!(list.draws, WndStates::default());
    let parts = &combo.parts;
    assert_eq!(named(&parts.drop_down.enabled), [Some("Drop".to_owned())]);
    assert_eq!(
        named(&parts.edit_box.disabled),
        [Some("EditOff".to_owned())]
    );
    assert_eq!(
        named(&parts.list.hilite),
        [Some("Black".to_owned()), Some("RowLeft".to_owned())]
    );
    assert_eq!(counts(parts), [0, 0, 0, 0, 1, 1, 1]);
    assert_eq!(root.name, "Victorious.wnd:");
    assert_eq!(root.own_name(), "");
    assert_eq!(root.rect, [96, 120, 702, 345]);
    assert_eq!(root.font_size, 14);
    assert_eq!(root.label, None);
    assert_eq!(
        root.status,
        WndStatus {
            enabled: true,
            ..WndStatus::default()
        }
    );
    let fill = WndDraw {
        image: None,
        colors: WndColors {
            color: [47, 55, 168, 255],
            border: [2, 2, 2, 0],
        },
    };
    assert_eq!(root.draws.enabled[0], fill);
    assert_eq!(root.draws.enabled.len(), 2);
    assert!(root.draws.hilite.is_empty());

    assert_eq!(button.own_name(), "ButtonOk");
    assert_eq!(button.label.as_deref(), Some("GUI:MainMenu"));
    assert_eq!(button.font_size, 15);
    assert!(button.status.image);
    assert_eq!(
        button.text_colors.disabled,
        WndColors {
            color: [62, 64, 92, 255],
            border: [31, 32, 47, 255],
        }
    );
    assert_eq!(button.text_colors.hilite.color, [186, 255, 12, 255]);
    assert_eq!(button.images(0).enabled, Some("Buttons-Left"));
    assert_eq!(button.images(1).enabled, Some("Buttons-Middle"));
    assert_eq!(button.images(2).enabled, None);
    assert_eq!(button.images(0).hilite, None);
    assert!(!button.centered);

    assert_eq!(text.label, None);
    assert!(text.centered);
    assert_eq!(
        text.status,
        WndStatus {
            enabled: true,
            image: false,
            hidden: true,
            see_through: true,
            no_input: true,
        }
    );
}

#[test]
fn the_import_adds_a_window_of_an_image_under_a_parent_and_sets_a_window_s_images() {
    let child = |own: &str, children: &[String]| {
        samples::window(
            "USER",
            &format!("A.wnd:{own}"),
            [0, 0, 10, 10],
            "ENABLED",
            "",
            children,
        )
    };
    let text = child(
        "Root",
        &[child("Marker", &[child("Inner", &[])]), child("After", &[])],
    );
    let mut file = WndFile::read(text.as_bytes()).unwrap();
    assert_eq!(file.place_of("a.wnd:marker"), Some(1));
    assert_eq!(file.place_of("A.wnd:None"), None);
    // Two windows after the marker's own child, the window after them moved by two, its parent
    // the root still.
    let added = ["One", "Two"].map(|image| WndWindow::image([1, 2, 3, 4], image));
    file.add_children(1, added);
    let names: Vec<(&str, Option<usize>)> = (file.windows.iter())
        .map(|window| (window.own_name(), window.parent))
        .collect();
    assert_eq!(
        names,
        [
            ("Root", None),
            ("Marker", Some(0)),
            ("Inner", Some(1)),
            ("", Some(1)),
            ("", Some(1)),
            ("After", Some(0)),
        ]
    );
    let one = &file.windows[3];
    assert_eq!(one.rect, [1, 2, 3, 4]);
    assert_eq!(one.images(0).enabled, Some("One"));
    assert_eq!(one.images(0).disabled, Some("One"));
    assert_eq!(one.images(0).hilite, Some("One"));
    assert!(one.status.no_input);
    assert!(one.status.image);
    assert_eq!(one.creation, file.size);
    // A window's images set where given, a state of none kept; a state of no draw data takes one.
    let after = &mut file.windows[5];
    after.draws.disabled = Vec::new();
    after.set_images(WndStates {
        enabled: Some("On"),
        disabled: Some("Off"),
        hilite: None,
    });
    assert!(after.status.image);
    assert_eq!(after.images(0).enabled, Some("On"));
    assert_eq!(after.images(0).disabled, Some("Off"));
    assert_eq!(after.images(0).hilite, None);
    // A draw callback of `W3DNoDraw` draws nothing; another draws by its kind.
    let drawn = |callback: &str| {
        let fields = format!("  DRAWCALLBACK = \"{callback}\";\n");
        let text = samples::window("USER", "A.wnd:B", [0, 0, 1, 1], "ENABLED", &fields, &[]);
        WndFile::read(text.as_bytes()).unwrap().windows[0].drawn
    };
    assert_eq!(drawn("W3DNoDraw"), WndDrawn::Nothing);
    assert_eq!(drawn("W3DLeftHUDDraw"), WndDrawn::Drawn);
}

#[test]
fn a_layout_refuses_a_stray_end_an_open_window_and_a_field_it_cannot_read() {
    assert_eq!(WndFile::read(b"END\n"), Err(WndError::StrayEnd { line: 1 }));
    assert_eq!(WndFile::read(b"WINDOW\n"), Err(WndError::Unclosed));
    assert_eq!(
        WndFile::read(b"FILE_VERSION = 2;\n"),
        Err(WndError::NoWindow)
    );
    let window = |field: &str| format!("WINDOW\n{field}\nEND\n");
    let read = |field: &str| WndFile::read(window(field).as_bytes());
    assert_eq!(
        read("  WINDOWTYPE = WIDGET;"),
        Err(WndError::Kind { line: 2 })
    );
    assert_eq!(
        read("  SCREENRECT = UPPERLEFT: 1 2, BOTTOMRIGHT: 3;"),
        Err(WndError::Value { line: 2 })
    );
    assert_eq!(
        read("  ENABLEDDRAWDATA = IMAGE: X, COLOR: 256 0 0 0, BORDERCOLOR: 0 0 0 0;"),
        Err(WndError::Value { line: 2 })
    );
    assert_eq!(read("  NAME = Unquoted;"), Err(WndError::Value { line: 2 }));
    // A gadget's data of a label out of its place, or of a number past an `i32`.
    assert_eq!(
        read("  SLIDERDATA = MAXVALUE: 1, MINVALUE: 0;"),
        Err(WndError::Value { line: 2 })
    );
    assert_eq!(
        read("  RADIOBUTTONDATA = GROUP: 2147483648;"),
        Err(WndError::Value { line: 2 })
    );
    // A list whose column widths are not one of each of its columns, or of a column alone.
    for columns in [
        "COLUMNS: 2, COLUMNSWIDTH: 100",
        "COLUMNS: 1, COLUMNSWIDTH: 100",
    ] {
        assert_eq!(
            read(&format!(
                "  LISTBOXDATA = SCROLLBAR: 1, MULTISELECT: 0, {columns}, FORCESELECT: 1;"
            )),
            Err(WndError::Value { line: 2 })
        );
    }
    assert_eq!(
        read("  LISTBOXDATA = MULTISELECT: 0, COLUMNS: 1;"),
        Err(WndError::Value { line: 2 })
    );
    assert_eq!(read("  FONT = NAME: \"A\","), Err(WndError::Unclosed));
    // A window made at another resolution than the first.
    let rect = |height| {
        format!(
            "  SCREENRECT = UPPERLEFT: 0 0, BOTTOMRIGHT: 1 1, CREATIONRESOLUTION: 800 {height};"
        )
    };
    let two = format!("{}{}", window(&rect(600)), window(&rect(480)));
    assert_eq!(
        WndFile::read(two.as_bytes()),
        Err(WndError::Resolution { line: 4 })
    );
}
