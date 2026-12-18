use campfire_codec::Toml;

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
    let file = ShellFile::new(menu, ShellScreens::default()).unwrap();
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
        ShellFile::new(menu, ShellScreens::default()).unwrap_err(),
        ShellFileError::NoSetup(name("button_skirmish"))
    );
    let options = vec![button("button_options", MenuAction::Options)];
    let menu = MainMenu::new(name("main_menu"), menus, options).unwrap();
    assert_eq!(
        ShellFile::new(menu.clone(), ShellScreens::default()).unwrap_err(),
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
    let file = ShellFile::new(menu, screens).unwrap();
    assert_eq!(file.options(), Some(&options));
    let text = Toml::write(&file);
    assert!(text.contains("action = \"options\""));
    assert_eq!(Toml::parse::<ShellFile>(&text).unwrap(), file);
    // A button that opens the lobby, in a shell of none, and in a shell of one.
    let lobby = vec![button("button_network", MenuAction::Lobby)];
    let menu = MainMenu::new(name("main_menu"), vec![name("main")], lobby).unwrap();
    assert_eq!(
        ShellFile::new(menu.clone(), ShellScreens::default()).unwrap_err(),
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
    let file = ShellFile::new(menu.clone(), screens).unwrap();
    assert_eq!(file.lobby(), Some(&lobby));
    // A lobby that hosts opens the setup, which a shell of none lacks.
    let mut hosting = lobby.fields().clone();
    hosting.host = Some(name("host"));
    let screens = ShellScreens {
        lobby: Some(LobbyMenu::new(hosting).unwrap()),
        ..ShellScreens::default()
    };
    assert_eq!(
        ShellFile::new(menu, screens).unwrap_err(),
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
