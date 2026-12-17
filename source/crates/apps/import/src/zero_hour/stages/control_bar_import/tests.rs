use campfire_client_files::{ByState, LayoutWindow, PixelRect, WindowDraw};
use campfire_math::Num;

use super::*;
use crate::zero_hour::format::ini::control_bar_scheme_ini::samples::CONTROL_BAR_SCHEMES;
use crate::zero_hour::format::wnd::wnd_file::WndFile;
use crate::zero_hour::format::wnd::wnd_file::samples::control_bar;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::samples::declared;
use crate::zero_hour::stages::layout_import::samples::{Sources, sign};
use crate::zero_hour::stages::panel_import::PanelImport;

fn layout() -> ArchiveLayout {
    ArchiveLayout {
        path: ArchivePath::of("window\\controlbar.wnd"),
        file: WndFile::read(control_bar().as_bytes()).unwrap(),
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
}

/// The bar of `schemes` for `factions`.
fn convert(schemes: &ControlBarSchemeIni, factions: &[FactionStart]) -> Converted {
    let sources = Sources::new();
    let (mut panel, mut losses) = (PanelImport::default(), LossLog::default());
    let bar = {
        let mut import = sources.import(&mut panel, &mut losses);
        ControlBarImport::convert(&layout(), schemes, factions, &mut import)
    };
    let losses = (losses.finish().into_iter())
        .filter_map(|loss| match loss {
            ImportLoss::Panel(dropped) => Some((dropped.name, dropped.cause)),
            _ => None,
        })
        .collect();
    Converted { bar, losses }
}

/// The window of `layout` named `name`.
fn window<'a>(layout: &'a LayoutFile, name: &str) -> &'a LayoutWindow {
    &layout.windows()[layout.place_of(name).unwrap()]
}

#[test]
fn each_side_takes_its_scheme_s_layout_and_one_of_none_the_observer_s() {
    let factions = [faction("america", "America"), faction("china", "China")];
    let Converted { bar, losses } = convert(&schemes(CONTROL_BAR_SCHEMES), &factions);
    let ControlBarImport { layouts, bar } = bar.unwrap().unwrap();
    // China's side takes no scheme, nor `Default`, so its players see the observer's bar.
    assert_eq!(losses, [("China".to_owned(), PanelDropCause::NoScheme)]);
    let (america, observer) = (
        declared("control_bar_america8x6"),
        declared("control_bar_observer8x6"),
    );
    assert_eq!(layouts.keys().collect::<Vec<_>>(), [&america, &observer]);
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
    let Converted { bar, losses } = convert(&schemes(big), &[]);
    let ControlBarImport { layouts, bar } = bar.unwrap().unwrap();
    assert!(losses.is_empty());
    assert!(bar.layouts.is_empty());
    let options = window(&layouts[&bar.unpicked], "button_options");
    assert_eq!(options.rect, PixelRect::new(100, 200, 120, 220).unwrap());
    // Of no observer's scheme nor `Default`, no bar.
    let Converted { bar, losses } = convert(&schemes(""), &[faction("america", "America")]);
    assert!(bar.unwrap().is_none());
    assert_eq!(losses, [("Observer".to_owned(), PanelDropCause::NoScheme)]);
    // Two schemes whose names give one layout's name refuse.
    let clashing = "ControlBarScheme aB\n Side X\nEnd\nControlBarScheme A_B\n Side Y\nEnd\n\
                    ControlBarScheme Watch\n Side Observer\nEnd\n";
    let factions = [faction("x", "X"), faction("y", "Y")];
    let clashed = convert(&schemes(clashing), &factions).bar;
    assert!(matches!(
        clashed,
        Err(ZeroHourError::Name(NameError::Clash(NameClash { space: NameSpace::Scheme, ref first, ref second })))
            if first == "aB" && second == "A_B"
    ));
}
