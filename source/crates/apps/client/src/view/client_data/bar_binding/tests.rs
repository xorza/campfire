use std::collections::BTreeMap;
use std::num::NonZeroU16;

use campfire_client_files::{
    BarTexts, BarWindows, ByState, ControlBar, LayoutFile, LayoutWindow, PixelRect, ShortcutBar,
    ShortcutButton, TextAlign, WindowKind, WindowText,
};
use campfire_common::DeclaredName;
use campfire_values::TextId;

use crate::layout_bind_error::LayoutBindError;
use crate::view::client_data::bar_binding::{
    BarBinding, BarPlaces, BoundShortcuts, ShortcutPlaces,
};
use crate::view::client_data::end_binding::samples::name;

/// The windows of a bar of 2 places and 1 entry of the queue, in the order `layout` lays them.
const WINDOWS: [&str; 14] = [
    "panel",
    "place1",
    "place2",
    "queue1",
    "site",
    "site_text",
    "site_cancel",
    "funds",
    "minimap",
    "power_bar",
    "idle_workers",
    "perks",
    "beacon",
    "diplomacy",
];

/// A layout `width` wide of a root and each of `windows` under it, `texts` of a text.
fn layout(width: u16, windows: &[&str], texts: &[&str]) -> LayoutFile {
    let window = |own: &str, parent| LayoutWindow {
        name: Some(name(own)),
        parent,
        rect: PixelRect::new(0, 0, 10, 10).unwrap(),
        kind: WindowKind::Plain,
        draws: ByState::default(),
        text: texts.contains(&own).then(|| WindowText {
            id: None,
            size: 8.0,
            align: TextAlign::Centered,
            shadow_offset: [0, 0],
            colors: ByState::default(),
        }),
        hidden: false,
        disabled: false,
        passes: false,
    };
    let mut laid = vec![window("root", None)];
    laid.extend(windows.iter().map(|&own| window(own, Some(0))));
    let size = [width, 600].map(|edge| NonZeroU16::new(edge).unwrap());
    LayoutFile::new(size, laid).unwrap()
}

/// A bar of the choice `faction`: america's layout `wide`, china's and a player's of no pick
/// `narrow`, and america's shortcut bar `shortcuts` of 1 button.
fn bar() -> ControlBar {
    ControlBar {
        choice: name("faction"),
        layouts: BTreeMap::from([
            (name("america"), name("wide")),
            (name("china"), name("narrow")),
        ]),
        unpicked: name("narrow"),
        windows: BarWindows {
            panel: name("panel"),
            places: vec![name("place1"), name("place2")],
            queue: vec![name("queue1")],
            site: name("site"),
            site_text: name("site_text"),
            site_cancel: name("site_cancel"),
            funds: name("funds"),
            minimap: name("minimap"),
            power_bar: name("power_bar"),
            idle_workers: name("idle_workers"),
            perks: name("perks"),
            beacon: name("beacon"),
            diplomacy: name("diplomacy"),
        },
        texts: BarTexts {
            funds: TextId::new("control-bar-funds").unwrap(),
            site: TextId::new("control-bar-site").unwrap(),
        },
        shortcuts: BTreeMap::from([(
            name("america"),
            ShortcutBar {
                layout: name("shortcuts"),
                root: name("shortcut_root"),
                buttons: vec![ShortcutButton {
                    button: name("button1"),
                    frame: name("frame1"),
                }],
                actions: vec![name("paradrop")],
            },
        )]),
    }
}

/// The windows of a shortcut bar of 1 button, in the order its layout lays them.
const SHORTCUT_WINDOWS: [&str; 3] = ["shortcut_root", "frame1", "button1"];

/// The bar's layouts, told apart by their widths, each read once.
fn read(reads: &mut Vec<DeclaredName>) -> impl FnMut(&DeclaredName) -> Option<LayoutFile> {
    |layout_name: &DeclaredName| {
        reads.push(layout_name.clone());
        let width = match layout_name.as_str() {
            "wide" => 801,
            "narrow" => 800,
            "shortcuts" => return Some(layout(800, &SHORTCUT_WINDOWS, &[])),
            _ => return None,
        };
        Some(layout(width, &WINDOWS, &["site_text", "funds"]))
    }
}

#[test]
fn a_bar_binds_each_layout_once_and_a_player_takes_its_pick_s_or_the_unpicked_one() {
    let mut reads = Vec::new();
    let bound = BarBinding::bind(bar(), 2, read(&mut reads)).unwrap();
    // The unpicked layout first, then america's; china's is the unpicked one, read once; then
    // america's shortcut bar's.
    assert_eq!(reads, [name("narrow"), name("wide"), name("shortcuts")]);
    assert_eq!(
        bound.shortcuts,
        BTreeMap::from([(
            name("america"),
            BoundShortcuts {
                layout: layout(800, &SHORTCUT_WINDOWS, &[]),
                root: 1,
                buttons: vec![ShortcutPlaces {
                    button: 3,
                    frame: 2
                }],
                actions: vec![name("paradrop")],
            },
        )])
    );
    assert_eq!(bound.unpicked, 0);
    assert_eq!(
        bound.picks,
        BTreeMap::from([(name("america"), 1), (name("china"), 0)])
    );
    assert_eq!(bound.choice, name("faction"));
    let width = |pick: Option<&str>| {
        let pick = pick.map(name);
        bound.layouts[bound.layout_of(pick.as_ref())].layout.size()[0].get()
    };
    assert_eq!(
        [
            width(Some("america")),
            width(Some("china")),
            width(Some("gla")),
            width(None)
        ],
        [801, 800, 800, 800]
    );
    // Each window at its place, the root at 0.
    assert_eq!(
        bound.layouts[0].places,
        BarPlaces {
            panel: 1,
            places: vec![2, 3],
            queue: vec![4],
            site: 5,
            site_text: 6,
            site_cancel: 7,
            funds: 8,
            minimap: 9,
            power_bar: 10,
            idle_workers: 11,
            perks: 12,
            beacon: 13,
            diplomacy: 14,
        }
    );
}

#[test]
fn a_bar_refuses_a_layout_that_does_not_read_a_window_it_lacks_a_text_of_none_and_other_places() {
    let mut reads = Vec::new();
    // Places other than the panel's 3 cells.
    assert_eq!(
        BarBinding::bind(bar(), 3, read(&mut reads)).unwrap_err(),
        LayoutBindError::Places {
            places: 2,
            cells: 3
        }
    );
    assert!(reads.is_empty());
    let mut unknown = bar();
    unknown.layouts.insert(name("gla"), name("missing"));
    assert_eq!(
        BarBinding::bind(unknown, 2, read(&mut reads)).unwrap_err(),
        LayoutBindError::NoLayout(name("missing"))
    );
    let lacking = |_: &DeclaredName| Some(layout(800, &WINDOWS[..11], &["site_text", "funds"]));
    assert_eq!(
        BarBinding::bind(bar(), 2, lacking).unwrap_err(),
        LayoutBindError::NoWindow {
            layout: name("narrow"),
            window: name("perks"),
        }
    );
    let mut unread = bar();
    unread.shortcuts.get_mut(&name("america")).unwrap().layout = name("lost");
    assert_eq!(
        BarBinding::bind(unread, 2, read(&mut reads)).unwrap_err(),
        LayoutBindError::NoLayout(name("lost"))
    );
    let mut frameless = bar();
    frameless
        .shortcuts
        .get_mut(&name("america"))
        .unwrap()
        .buttons[0]
        .frame = name("frame2");
    assert_eq!(
        BarBinding::bind(frameless, 2, read(&mut reads)).unwrap_err(),
        LayoutBindError::NoWindow {
            layout: name("shortcuts"),
            window: name("frame2"),
        }
    );
    let textless = |_: &DeclaredName| Some(layout(800, &WINDOWS, &["site_text"]));
    assert_eq!(
        BarBinding::bind(bar(), 2, textless).unwrap_err(),
        LayoutBindError::Kind {
            layout: name("narrow"),
            window: name("funds"),
            kind: "text",
        }
    );
}
