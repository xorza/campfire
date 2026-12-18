use campfire_client_files::{ByState, LayoutWindow, PixelRect, WindowDraw};
use campfire_math::Num;

use super::*;
use crate::zero_hour::format::ini::control_bar_scheme_ini::samples::CONTROL_BAR_SCHEMES;
use crate::zero_hour::format::wnd::wnd_file::WndFile;
use crate::zero_hour::format::wnd::wnd_file::samples::{control_bar, power_shortcuts};
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::samples::declared;
use crate::zero_hour::stages::layout_import::samples::{Sources, sign};
use crate::zero_hour::stages::panel_import::PanelImport;
use crate::zero_hour::stages::shortcut_import::FactionShortcuts;
use crate::zero_hour::types::text_pattern::TextPattern;

/// The bar's layout and America's shortcut bar's.
fn layouts() -> BarLayouts {
    let read = |path: &str, text: String| ArchiveLayout {
        path: ArchivePath::of(path),
        file: WndFile::read(text.as_bytes()).unwrap(),
    };
    BarLayouts {
        bar: read("window\\controlbar.wnd", control_bar()),
        shortcuts: BTreeMap::from([(
            US.to_owned(),
            read("window\\genpowersshortcutbarus.wnd", power_shortcuts()),
        )]),
    }
}

/// The label of a site's line, which the fixture's string table lacks.
const SITE: &str = "CONTROLBAR:UnderConstructionDesc";

/// America's shortcut bar's layout, as its template names it.
const US: &str = "GenPowersShortcutBarUS.wnd";

/// The shortcut bars of `factions`, each of `count` buttons and a paradrop's action.
fn shortcuts(factions: &[&str], count: u8) -> ShortcutImport {
    let bars = factions.iter().map(|faction| {
        let held = FactionShortcuts {
            window: US.to_owned(),
            count,
            actions: vec![declared("paradrop_power")],
        };
        (declared(faction), held)
    });
    ShortcutImport {
        bars: bars.collect(),
    }
}

fn schemes(text: &str) -> ControlBarSchemeIni {
    let mut schemes = ControlBarSchemeIni::default();
    schemes.read(text.as_bytes()).unwrap();
    schemes
}

fn faction(name: &str, side: &str) -> FactionStart {
    FactionStart {
        name: declared(name),
        building: declared("command_center"),
        units: Vec::new(),
        angle: Num::ZERO,
        offset: Num::ZERO,
        inner: Num::ZERO,
        outer: Num::ZERO,
        side: Some(side.to_owned()),
        base_side: None,
        locked: false,
    }
}

/// A bar converted, and the panel's losses it wrote, past the windows'.
#[derive(Debug)]
struct Converted {
    bar: Result<Option<ControlBarImport>, ZeroHourError>,
    losses: Vec<(String, PanelDropCause)>,
    texts: BTreeMap<String, TextPattern>,
}

/// The bar of `schemes` for `factions`, of the shortcut bars `shortcuts`.
fn convert(
    schemes: &ControlBarSchemeIni,
    factions: &[FactionStart],
    shortcuts: &ShortcutImport,
) -> Converted {
    let sources = Sources::new();
    let (mut panel, mut losses) = (PanelImport::default(), LossLog::default());
    let layouts = layouts();
    let texts;
    let bar = {
        let mut import = sources.import(&mut panel, &mut losses);
        let sources = BarSources {
            layouts: &layouts,
            schemes,
            factions,
            shortcuts,
            money: &declared("money"),
        };
        let bar = ControlBarImport::convert(sources, &mut import);
        texts = import.texts;
        bar
    };
    let losses = (losses.finish().into_iter())
        .filter_map(|loss| match loss {
            ImportLoss::Panel(dropped) => Some((dropped.name, dropped.cause)),
            _ => None,
        })
        .collect();
    Converted { bar, losses, texts }
}

/// The window of `layout` named `name`.
fn window<'a>(layout: &'a LayoutFile, name: &str) -> &'a LayoutWindow {
    &layout.windows()[layout.place_of(name).unwrap()]
}

#[test]
fn each_side_takes_its_scheme_s_layout_and_one_of_none_the_observer_s() {
    let factions = [faction("america", "America"), faction("china", "China")];
    let shortcuts = shortcuts(&["america"], 2);
    let Converted { bar, losses, texts } =
        convert(&schemes(CONTROL_BAR_SCHEMES), &factions, &shortcuts);
    let ControlBarImport { layouts, bar } = bar.unwrap().unwrap();
    // China's side takes no scheme, nor `Default`, so its players see the observer's bar; the
    // site's line's label is none of the string table's, so it shows its percent alone.
    assert_eq!(
        losses,
        [
            ("China".to_owned(), PanelDropCause::NoScheme),
            (SITE.to_owned(), PanelDropCause::LineText),
        ]
    );
    // The money's line is its format string, its `%d` the money's amount.
    assert_eq!(
        bar.texts,
        BarTexts {
            funds: TextId::new("control-bar-funds").unwrap(),
            site: TextId::new("control-bar-site").unwrap(),
        }
    );
    assert_eq!(
        texts
            .iter()
            .map(|(id, text)| (id.as_str(), text.fluent()))
            .collect::<Vec<_>>(),
        [
            ("control-bar-funds", "$ { $money }".to_owned()),
            ("control-bar-site", "{ $percent }".to_owned()),
        ]
    );
    let (america, observer) = (
        declared("control_bar_america8x6"),
        declared("control_bar_observer8x6"),
    );
    let america_shortcuts = declared("shortcuts_america");
    assert_eq!(
        layouts.keys().collect::<Vec<_>>(),
        [&america, &observer, &america_shortcuts]
    );
    // America's shortcut bar: its first 2 buttons, each in its frame, of the 3 its layout lays.
    assert_eq!(
        bar.shortcuts,
        BTreeMap::from([(
            declared("america"),
            ShortcutBar {
                layout: america_shortcuts.clone(),
                root: declared("gen_powers_shortcut_bar_parent"),
                buttons: (1..=2)
                    .map(|at| ShortcutButton {
                        button: declared(&format!("button_command{at}")),
                        frame: declared(&format!("button_parent{at}")),
                    })
                    .collect(),
                actions: vec![declared("paradrop_power")],
            },
        )])
    );
    let laid = &layouts[&america_shortcuts];
    assert_eq!(laid.windows().len(), 7);
    assert_eq!(
        window(laid, "button_parent1").rect,
        PixelRect::new(752, 390, 800, 430).unwrap()
    );
    assert_eq!(
        bar.layouts,
        BTreeMap::from([
            (declared("america"), america.clone()),
            (declared("china"), observer.clone()),
        ])
    );
    assert_eq!(bar.unpicked, observer);
    assert_eq!(bar.choice, FactionStart::choice());
    let numbered = |own: &str, count: usize| -> Vec<DeclaredName> {
        (1..=count)
            .map(|at| declared(&format!("{own}{at:02}")))
            .collect()
    };
    assert_eq!(
        bar.windows,
        BarWindows {
            panel: declared("command_window"),
            places: numbered("button_command", 14),
            queue: numbered("button_queue", 9),
            site: declared("under_construction_window"),
            site_text: declared("under_construction_desc"),
            site_cancel: declared("button_cancel_construction"),
            funds: declared("money_display"),
            minimap: declared("left_hud"),
            power_bar: declared("power_window"),
            idle_workers: declared("button_idle_worker"),
            perks: declared("button_general"),
            beacon: declared("button_place_beacon"),
            diplomacy: declared("popup_communicator"),
        }
    );
    // America's options button at its scheme's corners, of its enabled and highlighted images,
    // its disabled none, as the scheme sets none; the right HUD of its image; the portrait and the
    // observer's window hidden.
    let laid = &layouts[&america];
    let options = window(laid, "button_options");
    assert_eq!(options.rect, PixelRect::new(184, 490, 220, 514).unwrap());
    assert_eq!(
        options.draws,
        ByState {
            enabled: WindowDraw::Image(sign(0, 0, 2, 2)),
            disabled: WindowDraw::None,
            hilite: WindowDraw::Image(sign(2, 0, 4, 2)),
        }
    );
    let right = window(laid, "right_hud");
    assert_eq!(right.draws.enabled, WindowDraw::Image(sign(0, 0, 2, 2)));
    assert!(window(laid, "win_unit_selected").hidden);
    assert!(window(laid, "observer_player_info_window").hidden);
    assert!(!window(laid, "left_hud").hidden);
    // Its parts after their markers, unnamed and passing the pointer: the background's layer 4,
    // the animating part's not read; then the foreground's layer 1, then its 9, drawn as 0.
    let after = |name: &str, count: usize| -> Vec<(PixelRect, WindowDraw, bool)> {
        let at = laid.place_of(name).unwrap();
        (laid.windows()[at + 1..at + 1 + count].iter())
            .inspect(|part| {
                assert_eq!(part.name, None);
                assert_eq!(part.parent, Some(u16::try_from(at).unwrap()));
                assert_eq!(part.draws.enabled, part.draws.hilite);
            })
            .map(|part| (part.rect, part.draws.enabled.clone(), part.passes))
            .collect()
    };
    let rect = |left, top, right, bottom| PixelRect::new(left, top, right, bottom).unwrap();
    assert_eq!(
        after("background_marker", 1),
        [(
            rect(0, 408, 800, 599),
            WindowDraw::Image(sign(0, 0, 4, 3)),
            true
        )]
    );
    assert_eq!(
        laid.place_of("command_window"),
        Some(laid.place_of("background_marker").unwrap() + 2)
    );
    assert_eq!(
        after("foreground_marker", 2),
        [
            (
                rect(0, 400, 800, 408),
                WindowDraw::Image(sign(0, 3, 4, 4)),
                true
            ),
            (
                rect(10, 20, 40, 60),
                WindowDraw::Image(sign(2, 0, 4, 2)),
                true
            ),
        ]
    );
    // The observer's scheme sets nothing: its options button stays where the layout lays it, and
    // its markers draw no part.
    let unset = &layouts[&observer];
    assert_eq!(window(unset, "button_options").rect, rect(1, 1, 2, 2));
    assert_eq!(
        unset.windows().len() + 3,
        laid.windows().len(),
        "the observer's bar lacks America's 3 parts"
    );
    // A window of `NOINPUT` passes the pointer; another takes it.
    assert!(window(unset, "background_marker").passes);
    assert!(!window(unset, "left_hud").passes);
}

#[test]
fn a_scheme_s_corners_scale_to_the_layout_and_no_observer_s_scheme_leaves_no_bar() {
    // A scheme made at 1600 by 1200 lays its corners at half on the layout's 800 by 600.
    let big = "ControlBarScheme Big\n Side Observer\n ScreenCreationRes X:1600 Y:1200\n \
               OptionsUL X:200 Y:400\n OptionsLR X:240 Y:440\nEnd\n";
    let none = ShortcutImport::default();
    let Converted { bar, losses, .. } = convert(&schemes(big), &[], &none);
    let ControlBarImport { layouts, bar } = bar.unwrap().unwrap();
    assert_eq!(losses, [(SITE.to_owned(), PanelDropCause::LineText)]);
    assert!(bar.layouts.is_empty());
    let options = window(&layouts[&bar.unpicked], "button_options");
    assert_eq!(options.rect, PixelRect::new(100, 200, 120, 220).unwrap());
    // Of no observer's scheme nor `Default`, no bar.
    let america = [faction("america", "America")];
    let Converted { bar, losses, .. } = convert(&schemes(""), &america, &none);
    assert!(bar.unwrap().is_none());
    assert_eq!(losses, [("Observer".to_owned(), PanelDropCause::NoScheme)]);
    // Two schemes whose names give one layout's name refuse.
    let clashing = "ControlBarScheme aB\n Side X\nEnd\nControlBarScheme A_B\n Side Y\nEnd\n\
                    ControlBarScheme Watch\n Side Observer\nEnd\n";
    let factions = [faction("x", "X"), faction("y", "Y")];
    let clashed = convert(&schemes(clashing), &factions, &none).bar;
    assert!(matches!(
        clashed,
        Err(ZeroHourError::Name(NameError::Clash(NameClash { space: NameSpace::Scheme, ref first, ref second })))
            if first == "aB" && second == "A_B"
    ));
    // A shortcut bar of more buttons than its layout lays refuses.
    let past = convert(&schemes(big), &[], &shortcuts(&["america"], 4)).bar;
    assert!(matches!(
        past,
        Err(ZeroHourError::NoWindow { ref window, .. }) if window == "ButtonCommand4"
    ));
}
