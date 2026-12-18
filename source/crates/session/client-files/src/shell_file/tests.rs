use campfire_codec::Toml;
use campfire_common::MapName;

use super::*;
use crate::lobby_menu::LobbyMenuFields;
use crate::options_menu::OptionsMenuFields;

fn name(text: &str) -> DeclaredName {
    DeclaredName::new(text).unwrap()
}

fn button(window: &str, action: MenuAction) -> MenuButton {
    MenuButton {
        window: name(window),
        action,
    }
}

#[test]
fn a_main_menu_shows_its_own_drop_downs_and_reads_as_it_writes() {
    let menus = vec![name("main"), name("single")];
    let buttons = vec![
        button("button_single", MenuAction::Show(name("single"))),
        button("button_back", MenuAction::Show(name("main"))),
        button("button_exit", MenuAction::Leave),
    ];
    let menu = MainMenu::new(name("main_menu"), menus.clone(), buttons).unwrap();
    let file = ShellFile::new(menu, ShellScreens::default(), Vec::new()).unwrap();
    let text = Toml::write(&file);
    assert_eq!(
        text,
        "[main_menu]\nlayout = \"main_menu\"\nmenus = [\"main\", \"single\"]\n\n\
         [[main_menu.buttons]]\nwindow = \"button_single\"\n\n\
         [main_menu.buttons.action]\nshow = \"single\"\n\n\
         [[main_menu.buttons]]\nwindow = \"button_back\"\n\n\
         [main_menu.buttons.action]\nshow = \"main\"\n\n\
         [[main_menu.buttons]]\nwindow = \"button_exit\"\naction = \"leave\"\n"
    );
    assert_eq!(Toml::parse::<ShellFile>(&text).unwrap(), file);
    // A drop-down the menu lacks, a window of two buttons, a drop-down named twice.
    let lacking = vec![button("button_multi", MenuAction::Show(name("multi")))];
    assert_eq!(
        MainMenu::new(name("main_menu"), menus.clone(), lacking).unwrap_err(),
        ShellFileError::NoMenu(name("multi"))
    );
    let twice = vec![
        button("button_exit", MenuAction::Leave),
        button("button_exit", MenuAction::Show(name("main"))),
    ];
    assert_eq!(
        MainMenu::new(name("main_menu"), menus.clone(), twice).unwrap_err(),
        ShellFileError::ButtonTwice(name("button_exit"))
    );
    assert_eq!(
        MainMenu::new(name("main_menu"), vec![name("main"), name("main")], vec![]).unwrap_err(),
        ShellFileError::MenuTwice(name("main"))
    );
    // A button that opens a setup or an options menu, in a shell of none.
    let setup = vec![button("button_skirmish", MenuAction::Setup)];
    let menu = MainMenu::new(name("main_menu"), menus.clone(), setup).unwrap();
    assert_eq!(
        ShellFile::new(menu, ShellScreens::default(), Vec::new()).unwrap_err(),
        ShellFileError::NoSetup(name("button_skirmish"))
    );
    let options = vec![button("button_options", MenuAction::Options)];
    let menu = MainMenu::new(name("main_menu"), menus, options).unwrap();
    assert_eq!(
        ShellFile::new(menu.clone(), ShellScreens::default(), Vec::new()).unwrap_err(),
        ShellFileError::NoOptions(name("button_options"))
    );
    let options = OptionsMenu::new(OptionsMenuFields {
        layout: name("options_menu"),
        accept: name("accept"),
        back: name("back"),
        defaults: None,
        sliders: Vec::new(),
    })
    .unwrap();
    let screens = ShellScreens {
        options: Some(options.clone()),
        ..ShellScreens::default()
    };
    let file = ShellFile::new(menu, screens, Vec::new()).unwrap();
    assert_eq!(file.options(), Some(&options));
    let text = Toml::write(&file);
    assert!(text.contains("action = \"options\""));
    assert_eq!(Toml::parse::<ShellFile>(&text).unwrap(), file);
    // A button that opens the lobby, in a shell of none, and in a shell of one.
    let lobby = vec![button("button_network", MenuAction::Lobby)];
    let menu = MainMenu::new(name("main_menu"), vec![name("main")], lobby).unwrap();
    assert_eq!(
        ShellFile::new(menu.clone(), ShellScreens::default(), Vec::new()).unwrap_err(),
        ShellFileError::NoLobby(name("button_network"))
    );
    let lobby = LobbyMenu::new(LobbyMenuFields {
        layout: name("lan_lobby"),
        sessions: name("games"),
        join: name("join"),
        back: name("back"),
        host: None,
        name: None,
        players: None,
        chat: None,
        session: None,
    })
    .unwrap();
    let screens = ShellScreens {
        lobby: Some(lobby.clone()),
        ..ShellScreens::default()
    };
    let file = ShellFile::new(menu.clone(), screens, Vec::new()).unwrap();
    assert_eq!(file.lobby(), Some(&lobby));
    // A lobby that hosts opens the setup, which a shell of none lacks.
    let mut hosting = lobby.fields().clone();
    hosting.host = Some(name("host"));
    let screens = ShellScreens {
        lobby: Some(LobbyMenu::new(hosting).unwrap()),
        ..ShellScreens::default()
    };
    assert_eq!(
        ShellFile::new(menu, screens, Vec::new()).unwrap_err(),
        ShellFileError::NoSetup(name("host"))
    );
    let text = Toml::write(&file);
    assert!(text.contains("action = \"lobby\"\n\n[lobby]\nlayout = \"lan_lobby\""));
    assert_eq!(Toml::parse::<ShellFile>(&text).unwrap(), file);
    let refused = "[main_menu]\nlayout = \"main_menu\"\n\n[[main_menu.buttons]]\n\
                   window = \"b\"\naction = { show = \"nowhere\" }\n";
    assert!(Toml::parse::<ShellFile>(refused).is_err());
    assert_eq!(ShellFile::path().as_str(), "client/shell.toml");
}

#[test]
fn a_campaign_button_picks_one_of_the_shells_campaigns_and_reads_as_it_writes() {
    // `button_usa` picks `usa` and shows `levels`, whose `button_easy` plays it at the option
    // `difficulty`'s 0.
    let menus = vec![name("main"), name("levels")];
    let pick = |campaign: &str, show: &str| MenuAction::Campaign {
        campaign: name(campaign),
        show: name(show),
    };
    let play = MenuAction::PlayCampaign {
        option: name("difficulty"),
        value: Scalar::Int(0),
    };
    let buttons = vec![
        button("button_usa", pick("usa", "levels")),
        button("button_easy", play.clone()),
    ];
    let menu = MainMenu::new(name("main_menu"), menus.clone(), buttons).unwrap();
    let map = |text: &str| MapName::parse(text).unwrap();
    let campaign = |text: &str, missions: &[&str]| ShellCampaign {
        name: name(text),
        missions: missions.iter().map(|mission| map(mission)).collect(),
    };
    let usa = campaign("usa", &["md_usa01", "md_usa02"]);
    let file = ShellFile::new(menu.clone(), ShellScreens::default(), vec![usa.clone()]).unwrap();
    assert_eq!(file.campaigns(), std::slice::from_ref(&usa));
    let text = Toml::write(&file);
    assert!(
        text.contains(
            "[main_menu.buttons.action.campaign]\ncampaign = \"usa\"\nshow = \"levels\"\n"
        )
    );
    assert!(text.contains(
        "[main_menu.buttons.action.play_campaign]\noption = \"difficulty\"\nvalue = 0\n"
    ));
    assert!(
        text.contains("[[campaigns]]\nname = \"usa\"\nmissions = [\"md_usa01\", \"md_usa02\"]\n")
    );
    assert_eq!(Toml::parse::<ShellFile>(&text).unwrap(), file);
    // A campaign the shell lacks, one named twice or of no mission, a play of a shell of none,
    // and a pick that shows a drop-down the menu lacks.
    let refused = |campaigns: Vec<ShellCampaign>| {
        ShellFile::new(menu.clone(), ShellScreens::default(), campaigns).unwrap_err()
    };
    assert_eq!(
        refused(vec![campaign("gla", &["md_gla01"])]),
        ShellFileError::NoCampaign(name("usa"))
    );
    assert_eq!(
        refused(vec![usa, campaign("usa", &["md_usa03"])]),
        ShellFileError::CampaignTwice(name("usa"))
    );
    assert_eq!(
        refused(vec![campaign("usa", &[])]),
        ShellFileError::NoMission(name("usa"))
    );
    let playing = MainMenu::new(name("main_menu"), menus.clone(), vec![button("b", play)]);
    assert_eq!(
        ShellFile::new(playing.unwrap(), ShellScreens::default(), Vec::new()).unwrap_err(),
        ShellFileError::NoCampaigns(name("b"))
    );
    let nowhere = vec![button("button_usa", pick("usa", "nowhere"))];
    assert_eq!(
        MainMenu::new(name("main_menu"), menus, nowhere).unwrap_err(),
        ShellFileError::NoMenu(name("nowhere"))
    );
}
