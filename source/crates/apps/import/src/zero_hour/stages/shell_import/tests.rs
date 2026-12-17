use campfire_client_files::{LayoutWindow, SetupSlot};

use super::*;
use crate::zero_hour::format::ini::locomotor_ini::samples::LOCOMOTORS;
use crate::zero_hour::format::ini::multiplayer_ini::samples::MULTIPLAYER;
use crate::zero_hour::format::ini::multiplayer_ini::{MoneyChoices, MultiplayerIni};
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::format::ini::object_ini::samples::{DEFAULT_OBJECTS, MORE_OBJECTS, OBJECTS};
use crate::zero_hour::format::ini::player_template_ini::samples::PLAYER_TEMPLATES;
use crate::zero_hour::format::wnd::wnd_file::WndFile;
use crate::zero_hour::format::wnd::wnd_file::samples::{main_menu, skirmish_setup};
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::loss::window_drop_cause::WindowDropCause;
use crate::zero_hour::rules::archive_layout::ArchiveLayout;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::color_choice::ColorChoice;
use crate::zero_hour::stages::layout_import::samples::{Sources, causes};
use crate::zero_hour::stages::limit_import::LimitImport;
use crate::zero_hour::stages::panel_import::PanelImport;
use crate::zero_hour::stages::skirmish_start::SkirmishStart;
use crate::zero_hour::types::import_names::ImportNames;

fn layouts(missing: &[&str]) -> ShellLayouts {
    let layout = |name: &str, text: &str| ArchiveLayout {
        path: ArchivePath::of(&format!("window\\menus\\{name}")),
        file: WndFile::read(text.as_bytes()).unwrap(),
    };
    let [setup, map_list] = skirmish_setup(missing);
    ShellLayouts {
        main_menu: layout("mainmenu.wnd", &main_menu(missing)),
        setup: layout("skirmishgameoptionsmenu.wnd", &setup),
        map_list: layout("skirmishmapselectmenu.wnd", &map_list),
    }
}

/// What the mode of one faction, `america`, of the side `AmericaSide`, and of the colors `gold`
/// and `red`, offers the setup.
#[derive(Debug)]
struct Offered {
    start: SkirmishStart,
    colors: ColorChoice,
    money: MoneyChoices,
    limits: LimitImport,
}

impl Offered {
    fn new() -> Self {
        let mut rules = ZeroHourRules {
            ..ZeroHourRules::of_objects(ObjectIni::of(&[DEFAULT_OBJECTS, MORE_OBJECTS, OBJECTS]))
        };
        rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
        rules.templates.read(PLAYER_TEMPLATES.as_bytes()).unwrap();
        let mut start = SkirmishStart::of(&rules, &mut ImportNames::default()).unwrap();
        start.factions[0].side = Some("AmericaSide".to_owned());
        let mut multiplayer = MultiplayerIni::default();
        multiplayer.read(MULTIPLAYER.as_bytes()).unwrap();
        Self {
            start,
            colors: ColorChoice::of(&multiplayer).unwrap(),
            money: MoneyChoices {
                values: vec![5000, 10000],
                default: 10000,
            },
            limits: LimitImport {
                limits: BTreeMap::new(),
            },
        }
    }

    fn sources(&self) -> SetupSources<'_> {
        SetupSources {
            start: &self.start,
            colors: &self.colors,
            money: &self.money,
            limits: &self.limits,
        }
    }
}

#[test]
fn the_main_menu_shows_its_first_drop_down_and_binds_the_buttons_the_engine_holds() {
    let sources = Sources::new();
    let (mut panel, mut losses) = (PanelImport::default(), LossLog::default());
    let mut import = sources.import(&mut panel, &mut losses);
    let offered = Offered::new();
    let shell = ShellImport::convert(&layouts(&[]), offered.sources(), &mut import).unwrap();
    let texts = std::mem::take(&mut import.texts);
    drop(import);
    let name = |text: &str| DeclaredName::new(text).unwrap();
    let names: Vec<&str> = shell.layouts.keys().map(DeclaredName::as_str).collect();
    assert_eq!(names, ["main_menu", "skirmish", "skirmish_maps"]);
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
    let menu = shell.file.main_menu();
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
    // Seven buttons show a drop-down, Skirmish opens the setup and Exit leaves; Options has no
    // action yet.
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
            ("button_skirmish", MenuAction::Setup),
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
    // The rows' texts are the string table's, here none, so each is its label's own name, a
    // color of no label its name; the money's is the format's, `$%u` with none.
    let texts: Vec<(&str, &str)> = (texts.iter())
        .map(|(id, text)| (id.as_str(), text.as_str()))
        .collect();
    assert_eq!(
        texts,
        [
            ("setup-color-gold", "Gold"),
            ("setup-color-random", "???"),
            ("setup-color-red", "red"),
            ("setup-faction-america", "AmericaSide"),
            ("setup-money-10000", "$10000"),
            ("setup-money-5000", "$5000"),
            ("setup-player-closed", "Closed"),
            ("setup-player-easy", "EasyAI"),
            ("setup-player-medium", "MediumAI"),
            ("setup-player-open", "Open"),
            ("setup-random", "Random"),
            ("setup-team-0", "0"),
            ("setup-team-1", "1"),
            ("setup-team-2", "2"),
            ("setup-team-3", "3"),
            ("setup-team-4", "4"),
        ]
    );
    let setup = shell.file.setup().unwrap().fields();
    assert_eq!(setup.layout, name("skirmish"));
    assert_eq!(setup.slots.len(), 8);
    assert_eq!(
        setup.slots[7],
        SetupSlot {
            player: Some(name("combo_box_player7")),
            picks: vec![name("combo_box_player_template7"), name("combo_box_color7")],
            team: name("combo_box_team7"),
        }
    );
    let bots: Vec<Option<&str>> = (setup.players.iter())
        .map(|player| player.bot.as_ref().map(DeclaredName::as_str))
        .collect();
    assert_eq!(bots, [None, None, Some("builder"), Some("attacker")]);
    let teams: Vec<&str> = (setup.teams.teams.iter())
        .map(|team| team.name.as_str())
        .collect();
    assert_eq!(teams, ["player_1", "player_2", "player_3", "player_4"]);
    // A slot picks its faction, then its color, its rows the mode's colors in their order.
    let picked: Vec<&str> = (setup.picks.iter())
        .map(|pick| pick.choice.as_str())
        .collect();
    assert_eq!(picked, ["faction", "color"]);
    let colors: Vec<&str> = (setup.picks[1].values.iter())
        .map(|row| row.name.as_str())
        .collect();
    assert_eq!(colors, ["gold", "red"]);
    // The mode limits no type by an option, so the money is the one option, and the check box of
    // the limit draws disabled beside the other windows the engine holds nothing of.
    assert_eq!(setup.options.len(), 1);
    assert_eq!(setup.options[0].option, name("start_money"));
    let layout = &shell.layouts[&setup.layout];
    let named = |state: fn(&LayoutWindow) -> bool| {
        let windows = layout.windows().iter().filter(|window| state(window));
        windows
            .filter_map(|window| window.name.as_ref().map(DeclaredName::as_str))
            .collect::<Vec<&str>>()
    };
    assert_eq!(
        named(|window| window.disabled),
        [
            "slider_game_speed",
            "text_entry_player_name",
            "checkbox_limit_superweapons"
        ]
    );
    assert_eq!(named(|window| window.hidden).len(), 8);
    // The map list covers its 7 windows and 3 of each of the 8 slots.
    assert_eq!(setup.map_list.covers.len(), 31);
    assert_eq!(setup.map.starts, setup.map_list.starts);
    // A menu that lacks its exit is refused, and a setup that lacks its start.
    let (mut panel, mut losses) = (PanelImport::default(), LossLog::default());
    let mut import = sources.import(&mut panel, &mut losses);
    for lacking in ["ButtonExit", "ButtonStart", "ListboxMap"] {
        let layouts = layouts(&[lacking]);
        let refused = ShellImport::convert(&layouts, offered.sources(), &mut import).unwrap_err();
        assert!(
            matches!(&refused, ZeroHourError::NoWindow { window, .. } if window == lacking),
            "{refused:?}"
        );
    }
}
