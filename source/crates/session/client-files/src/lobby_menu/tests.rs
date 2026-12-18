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
        host: None,
        name: None,
        players: None,
        chat: None,
        session: None,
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
        ..fields.clone()
    };
    assert_eq!(
        LobbyMenu::new(twice).unwrap_err(),
        LobbyMenuError::WindowTwice(name("join"))
    );
    let refused = "layout = \"l\"\nsessions = \"s\"\njoin = \"s\"\nback = \"b\"\n";
    // Its host is bound once too, after its back.
    let hosting = LobbyMenuFields {
        host: Some(name("host")),
        ..fields.clone()
    };
    let windows: Vec<&str> = hosting.windows().map(DeclaredName::as_str).collect();
    assert_eq!(windows, ["games", "join", "back", "host"]);
    let lobby = LobbyMenu::new(hosting).unwrap();
    let text = Toml::write(&lobby);
    assert_eq!(
        text,
        "layout = \"lan_lobby\"\nsessions = \"games\"\njoin = \"join\"\nback = \"back\"\n\
         host = \"host\"\n"
    );
    assert_eq!(Toml::parse::<LobbyMenu>(&text).unwrap(), lobby);
    let twice = LobbyMenuFields {
        host: Some(name("join")),
        ..fields.clone()
    };
    assert_eq!(
        LobbyMenu::new(twice).unwrap_err(),
        LobbyMenuError::WindowTwice(name("join"))
    );
    assert!(Toml::parse::<LobbyMenu>(refused).is_err());
    // A name's entry and its clear are bound once too, among the others.
    let named = LobbyMenuFields {
        name: Some(LobbyName {
            entry: name("player"),
            clear: Some(name("clear")),
        }),
        ..fields.clone()
    };
    let lobby = LobbyMenu::new(named).unwrap();
    let text = Toml::write(&lobby);
    assert_eq!(
        text,
        "layout = \"lan_lobby\"\nsessions = \"games\"\njoin = \"join\"\nback = \"back\"\n\n\
         [name]\nentry = \"player\"\nclear = \"clear\"\n"
    );
    assert_eq!(Toml::parse::<LobbyMenu>(&text).unwrap(), lobby);
    // So are the players' list and the chat's windows.
    let talking = LobbyMenuFields {
        players: Some(name("players")),
        chat: Some(LobbyChat {
            lines: name("lines"),
            entry: name("line"),
            send: Some(name("send")),
        }),
        ..fields.clone()
    };
    let lobby = LobbyMenu::new(talking).unwrap();
    let text = Toml::write(&lobby);
    assert_eq!(
        text,
        "layout = \"lan_lobby\"\nsessions = \"games\"\njoin = \"join\"\nback = \"back\"\n\
         players = \"players\"\n\n[chat]\nlines = \"lines\"\nentry = \"line\"\nsend = \"send\"\n"
    );
    assert_eq!(Toml::parse::<LobbyMenu>(&text).unwrap(), lobby);
    for (players, send) in [("games", "send"), ("players", "lines"), ("line", "x")] {
        let twice = LobbyMenuFields {
            players: Some(name(players)),
            chat: Some(LobbyChat {
                lines: name("lines"),
                entry: name("line"),
                send: Some(name(send)),
            }),
            ..fields.clone()
        };
        assert!(LobbyMenu::new(twice).is_err(), "{players} {send}");
    }
    // So are the chosen session's windows.
    let shown = |window: &str, players: &str| LobbySession {
        window: name(window),
        host: name("host"),
        map: name("map"),
        players: name(players),
    };
    let showing = LobbyMenuFields {
        session: Some(shown("info", "roster")),
        ..fields.clone()
    };
    let windows: Vec<&str> = showing.windows().map(DeclaredName::as_str).collect();
    assert_eq!(
        windows,
        ["games", "join", "back", "info", "host", "map", "roster"]
    );
    let lobby = LobbyMenu::new(showing).unwrap();
    let text = Toml::write(&lobby);
    assert_eq!(
        text,
        "layout = \"lan_lobby\"\nsessions = \"games\"\njoin = \"join\"\nback = \"back\"\n\n\
         [session]\nwindow = \"info\"\nhost = \"host\"\nmap = \"map\"\nplayers = \"roster\"\n"
    );
    assert_eq!(Toml::parse::<LobbyMenu>(&text).unwrap(), lobby);
    for (window, players, twice) in [("info", "map", "map"), ("games", "roster", "games")] {
        let refused = LobbyMenuFields {
            session: Some(shown(window, players)),
            ..fields.clone()
        };
        assert_eq!(
            LobbyMenu::new(refused).unwrap_err(),
            LobbyMenuError::WindowTwice(name(twice))
        );
    }
    for (entry, clear) in [("join", "clear"), ("player", "player"), ("player", "back")] {
        let twice = LobbyMenuFields {
            name: Some(LobbyName {
                entry: name(entry),
                clear: Some(name(clear)),
            }),
            ..fields.clone()
        };
        assert!(LobbyMenu::new(twice).is_err(), "{entry} {clear}");
    }
}
