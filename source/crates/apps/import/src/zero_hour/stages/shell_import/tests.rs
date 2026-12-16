use super::*;
use crate::zero_hour::format::wnd::wnd_file::WndFile;
use crate::zero_hour::format::wnd::wnd_file::samples::main_menu;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::loss::window_drop_cause::WindowDropCause;
use crate::zero_hour::stages::layout_import::samples::{Sources, causes};
use crate::zero_hour::stages::panel_import::PanelImport;

fn layouts(missing: &[&str]) -> ShellLayouts {
    ShellLayouts {
        main_menu: ArchiveLayout {
            path: ArchivePath::of("window\\menus\\mainmenu.wnd"),
            file: WndFile::read(main_menu(missing).as_bytes()).unwrap(),
        },
    }
}

#[test]
fn the_main_menu_shows_its_first_drop_down_and_binds_the_buttons_the_engine_holds() {
    let sources = Sources::new();
    let (mut panel, mut losses) = (PanelImport::default(), LossLog::default());
    let mut import = sources.import(&mut panel, &mut losses);
    let shell = ShellImport::convert(&layouts(&[]), &mut import).unwrap();
    assert!(import.texts.is_empty());
    drop(import);
    let name = |text: &str| DeclaredName::new(text).unwrap();
    let names: Vec<&str> = shell.layouts.keys().map(DeclaredName::as_str).collect();
    assert_eq!(names, ["main_menu"]);
    // The main drop-down shows; the other four start hidden.
    let layout = &shell.layouts[&name("main_menu")];
    let hidden: Vec<&str> = (layout.windows().iter())
        .filter(|window| window.hidden)
        .filter_map(|window| window.name.as_ref().map(DeclaredName::as_str))
        .collect();
    assert_eq!(
        hidden,
        ["map_border", "map_border1", "map_border3", "map_border4"]
    );
    let menu = &shell.file.main_menu;
    assert_eq!(menu.layout(), &name("main_menu"));
    let menus: Vec<&str> = menu.menus().iter().map(DeclaredName::as_str).collect();
    assert_eq!(
        menus,
        [
            "map_border2",
            "map_border",
            "map_border1",
            "map_border3",
            "map_border4"
        ]
    );
    // Seven buttons show a drop-down and Exit leaves; Options and Skirmish have no action yet.
    let buttons: Vec<(&str, MenuAction)> = (menu.buttons().iter())
        .map(|button| (button.window.as_str(), button.action.clone()))
        .collect();
    let show = |menu: &str| MenuAction::Show(name(menu));
    assert_eq!(
        buttons,
        [
            ("button_single_player", show("map_border")),
            ("button_single_back", show("map_border2")),
            ("button_multiplayer", show("map_border1")),
            ("button_multi_back", show("map_border2")),
            ("button_load_replay", show("map_border3")),
            ("button_load_replay_back", show("map_border2")),
            ("button_diff_back", show("map_border")),
            ("button_exit", MenuAction::Leave),
        ]
    );
    // The fixture's string file lacks each of the 10 buttons' labels, so each drops its label.
    let causes = causes(losses);
    assert_eq!(causes.len(), 10);
    assert!(
        (causes.iter()).all(|(_, cause)| *cause == WindowDropCause::Label),
        "{causes:?}"
    );
    // A menu that lacks its exit is refused.
    let (mut panel, mut losses) = (PanelImport::default(), LossLog::default());
    let mut import = sources.import(&mut panel, &mut losses);
    let refused = ShellImport::convert(&layouts(&["ButtonExit"]), &mut import).unwrap_err();
    assert!(
        matches!(&refused, ZeroHourError::NoWindow { window, .. } if window == "ButtonExit"),
        "{refused:?}"
    );
}
