use campfire_client_files::{LayoutWindow, PlayerSetting, SetupSlot};

use super::*;
use crate::zero_hour::format::ini::audio_ini::AudioSettings;
use crate::zero_hour::format::ini::game_data_ini::GameDataIni;
use crate::zero_hour::format::ini::locomotor_ini::samples::LOCOMOTORS;
use crate::zero_hour::format::ini::multiplayer_ini::samples::MULTIPLAYER;
use crate::zero_hour::format::ini::multiplayer_ini::{MoneyChoices, MultiplayerIni};
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::format::ini::object_ini::samples::{DEFAULT_OBJECTS, MORE_OBJECTS, OBJECTS};
use crate::zero_hour::format::ini::player_template_ini::samples::PLAYER_TEMPLATES;
use crate::zero_hour::format::wnd::wnd_file::WndFile;
use crate::zero_hour::format::wnd::wnd_file::samples::{
    lan_lobby, main_menu, options_menu, skirmish_setup,
};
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
        options: layout("optionsmenu.wnd", &options_menu(missing)),
        lobby: layout("lanlobbymenu.wnd", &lan_lobby(missing)),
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
    audio: AudioSettings,
    game_data: GameDataIni,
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
            // The flat sounds at 80 %, the positional at 60 %, the speech at 70 %, the music
            // silent, and the scroll at half its factor.
            audio: AudioSettings {
                sound_volume: 0.8,
                sound_3d_volume: 0.6,
                speech_volume: 0.7,
                ..AudioSettings::default()
            },
            game_data: GameDataIni::default(),
        }
    }

    fn sources(&self) -> ShellSources<'_> {
        ShellSources {
            setup: SetupSources {
                start: &self.start,
                colors: &self.colors,
                money: &self.money,
                limits: &self.limits,
            },
            options: OptionsSources {
                audio: &self.audio,
                game_data: &self.game_data,
            },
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
    assert_eq!(
        names,
        [
            "lan_lobby",
            "main_menu",
            "options_menu",
            "skirmish",
            "skirmish_maps"
        ]
    );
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
    // Seven buttons show a drop-down, Skirmish opens the setup, Options the options, Network the
    // lobby and Exit leaves.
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
            ("button_options", MenuAction::Options),
            ("button_network", MenuAction::Lobby),
            ("button_exit", MenuAction::Leave),
        ]
    );
    // The fixture's string file lacks each of the 15 buttons' labels, the main menu's 11 and the
    // options' 4, so each drops its label; the lobby's buttons are of none.
    let causes = causes(losses);
    assert_eq!(causes.len(), 15);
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
            ("setup-player-hard", "HardAI"),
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
    assert_eq!(
        bots,
        [None, None, Some("easy"), Some("medium"), Some("hard")]
    );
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

#[test]
fn the_options_bind_the_sliders_of_the_settings_the_engine_holds_and_disable_the_other_widgets() {
    let sources = Sources::new();
    let (mut panel, mut losses) = (PanelImport::default(), LossLog::default());
    let mut import = sources.import(&mut panel, &mut losses);
    let offered = Offered::new();
    let shell = ShellImport::convert(&layouts(&[]), offered.sources(), &mut import).unwrap();
    let name = |text: &str| DeclaredName::new(text).unwrap();
    let options = shell.file.options().unwrap().fields();
    assert_eq!(options.layout, name("options_menu"));
    assert_eq!(
        [&options.accept, &options.back],
        [&name("button_accept"), &name("button_back")]
    );
    assert_eq!(options.defaults, Some(name("button_defaults")));
    // The sounds' own is the louder of 80 % and 60 %, the voices' the speech's 70 %, the scroll's
    // half its factor; the music, silent, takes no slider.
    let sliders: Vec<(&str, PlayerSetting, f32)> = (options.sliders.iter())
        .map(|slider| (slider.window.as_str(), slider.setting, slider.own))
        .collect();
    assert_eq!(
        sliders,
        [
            ("slider_sfxvolume", PlayerSetting::Sounds, 80.0),
            ("slider_voice_volume", PlayerSetting::Speech, 70.0),
            ("slider_scroll_speed", PlayerSetting::Scroll, 50.0),
        ]
    );
    // Every widget but a bound slider draws disabled, the hidden advanced options' too; a button
    // the client disables by its binding.
    let layout = &shell.layouts[&options.layout];
    let disabled: Vec<&str> = (layout.windows().iter())
        .filter(|window| window.disabled)
        .filter_map(|window| window.name.as_ref().map(DeclaredName::as_str))
        .collect();
    assert_eq!(
        disabled,
        [
            "slider_music_volume",
            "check_alternate_mouse",
            "check3_dshadows"
        ]
    );
    // A slider the layout lacks binds nothing; a menu that lacks its accept is refused.
    drop(import);
    let mut import = sources.import(&mut panel, &mut losses);
    let lacking = ShellImport::convert(
        &layouts(&["SliderSFXVolume"]),
        offered.sources(),
        &mut import,
    );
    let options = lacking.unwrap().file.options().unwrap().fields().clone();
    let settings: Vec<PlayerSetting> = options
        .sliders
        .iter()
        .map(|slider| slider.setting)
        .collect();
    assert_eq!(settings, [PlayerSetting::Speech, PlayerSetting::Scroll]);
    let refused = ShellImport::convert(&layouts(&["ButtonAccept"]), offered.sources(), &mut import);
    assert!(
        matches!(&refused, Err(ZeroHourError::NoWindow { window, .. }) if window == "ButtonAccept"),
        "{refused:?}"
    );
}

#[test]
fn the_lobby_binds_the_games_join_and_back_and_disables_the_other_widgets() {
    let sources = Sources::new();
    let (mut panel, mut losses) = (PanelImport::default(), LossLog::default());
    let mut import = sources.import(&mut panel, &mut losses);
    let offered = Offered::new();
    let shell = ShellImport::convert(&layouts(&[]), offered.sources(), &mut import).unwrap();
    let name = |text: &str| DeclaredName::new(text).unwrap();
    let lobby = shell.file.lobby().unwrap().fields();
    assert_eq!(
        [&lobby.layout, &lobby.sessions, &lobby.join, &lobby.back],
        [
            &name("lan_lobby"),
            &name("listbox_games"),
            &name("button_join"),
            &name("button_back")
        ]
    );
    // The lists of players and of the chat and the entries draw disabled; the buttons the client
    // disables by its binding, and the game's information stays a text.
    let layout = &shell.layouts[&lobby.layout];
    let disabled: Vec<&str> = (layout.windows().iter())
        .filter(|window| window.disabled)
        .filter_map(|window| window.name.as_ref().map(DeclaredName::as_str))
        .collect();
    assert_eq!(
        disabled,
        [
            "listbox_players",
            "listbox_chat_window_lan_lobby",
            "text_entry_chat",
            "text_entry_player_name"
        ]
    );
    // A lobby that lacks its join is refused.
    let refused = ShellImport::convert(&layouts(&["ButtonJoin"]), offered.sources(), &mut import);
    assert!(
        matches!(&refused, Err(ZeroHourError::NoWindow { window, .. }) if window == "ButtonJoin"),
        "{refused:?}"
    );
}
