use campfire_codec::Toml;

use super::*;

#[test]
fn a_lobby_binds_each_window_once_and_reads_as_it_writes() {
    let name = |text: &str| DeclaredName::new(text).unwrap();
    let fields = LobbyMenuFields {
        layout: name("lan_lobby"),
        sessions: name("games"),
        join: name("join"),
        back: name("back"),
    };
    let lobby = LobbyMenu::new(fields.clone()).unwrap();
    let text = Toml::write(&lobby);
    assert_eq!(
        text,
        "layout = \"lan_lobby\"\nsessions = \"games\"\njoin = \"join\"\nback = \"back\"\n"
    );
    assert_eq!(Toml::parse::<LobbyMenu>(&text).unwrap(), lobby);
    let twice = LobbyMenuFields {
        back: name("join"),
        ..fields
    };
    assert_eq!(
        LobbyMenu::new(twice).unwrap_err(),
        LobbyMenuError::WindowTwice(name("join"))
    );
    let refused = "layout = \"l\"\nsessions = \"s\"\njoin = \"s\"\nback = \"b\"\n";
    assert!(Toml::parse::<LobbyMenu>(refused).is_err());
}
