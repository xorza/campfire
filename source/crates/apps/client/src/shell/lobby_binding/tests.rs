use campfire_client_files::{
    EntryChars, EntryField, LayoutFile, LobbyMenu, LobbyMenuFields, LobbyName, LobbySession,
    WindowKind,
};
use campfire_common::DeclaredName;

use crate::layout_bind_error::LayoutBindError;
use crate::shell::lobby_binding::samples::{bots, layout, menu, name};
use crate::shell::lobby_binding::{BoundLobbyControl, LobbyBinding, LobbyControl};

#[test]
fn the_lobby_binds_its_list_and_buttons_and_disables_a_button_of_no_action() {
    let bound = LobbyBinding::bind(&menu(), &layout(&[60, 40]), bots()).unwrap();
    let control = |window, control| BoundLobbyControl { window, control };
    assert_eq!(
        bound.controls,
        [
            control(1, LobbyControl::Sessions),
            control(2, LobbyControl::Join),
            control(3, LobbyControl::Back),
            control(4, LobbyControl::Host),
            control(5, LobbyControl::Name),
            control(6, LobbyControl::ClearName),
            control(7, LobbyControl::Players),
            control(8, LobbyControl::Lines),
            control(9, LobbyControl::Line),
            control(10, LobbyControl::Say),
            control(11, LobbyControl::Session),
            control(12, LobbyControl::SessionHost),
            control(13, LobbyControl::SessionMap),
            control(14, LobbyControl::SessionPlayers),
        ]
    );
    assert_eq!(bound.columns(LobbyControl::Sessions), 2);
    assert_eq!(bound.columns(LobbyControl::SessionPlayers), 2);
    assert_eq!(bound.columns(LobbyControl::Players), 1);
    assert_eq!(bound.bot_shown(&name("hard")), Some("Hard Bot"));
    assert_eq!(bound.bot_shown(&name("walk")), None);
    assert_eq!(bound.window(LobbyControl::Back), Some(3));
    let disabled: Vec<&str> = (bound.layout.windows().iter())
        .filter(|window| window.disabled)
        .filter_map(|window| window.name.as_ref().map(DeclaredName::as_str))
        .collect();
    assert_eq!(disabled, ["direct"]);
    // A list of a button's window, or a window the layout lacks, is refused.
    for (sessions, refused) in [
        (
            "direct",
            LayoutBindError::Kind {
                layout: name("lobby"),
                window: name("direct"),
                kind: "list box",
            },
        ),
        (
            "chat",
            LayoutBindError::NoWindow {
                layout: name("lobby"),
                window: name("chat"),
            },
        ),
    ] {
        let menu = LobbyMenu::new(LobbyMenuFields {
            sessions: name(sessions),
            ..menu().fields().clone()
        })
        .unwrap();
        let bound = LobbyBinding::bind(&menu, &layout(&[100]), Vec::new());
        assert_eq!(bound.unwrap_err(), refused);
    }
    // A lobby of no name binds no entry, and leaves its clear disabled; a name's entry of a
    // button's window is refused, as is one that takes more than a name holds.
    let unnamed = LobbyMenu::new(LobbyMenuFields {
        name: None,
        host: None,
        ..menu().fields().clone()
    })
    .unwrap();
    let bound = LobbyBinding::bind(&unnamed, &layout(&[100]), Vec::new()).unwrap();
    assert_eq!(bound.window(LobbyControl::Name), None);
    assert!(bound.layout.windows()[6].disabled);
    // A lobby that hosts none binds no host, and leaves its button disabled.
    assert_eq!(bound.window(LobbyControl::Host), None);
    assert!(bound.layout.windows()[4].disabled);
    let entry_of = |entry: &str| {
        LobbyMenu::new(LobbyMenuFields {
            name: Some(LobbyName {
                entry: name(entry),
                clear: None,
            }),
            ..menu().fields().clone()
        })
        .unwrap()
    };
    let refused = LobbyBinding::bind(&entry_of("direct"), &layout(&[100]), Vec::new());
    assert_eq!(
        refused.unwrap_err(),
        LayoutBindError::Kind {
            layout: name("lobby"),
            window: name("direct"),
            kind: "entry field",
        }
    );
    // A name's entry of 33 characters is refused, as is a line's of 256: 32 and 255 bind.
    let widened = |at: usize, most_chars| {
        let mut windows = layout(&[100]).windows().to_vec();
        windows[at].kind = WindowKind::EntryField(EntryField {
            most_chars,
            chars: EntryChars::Any,
        });
        LayoutFile::new(layout(&[100]).size(), windows).unwrap()
    };
    assert!(LobbyBinding::bind(&entry_of("player"), &widened(5, 32), Vec::new()).is_ok());
    assert_eq!(
        LobbyBinding::bind(&entry_of("player"), &widened(5, 33), Vec::new()).unwrap_err(),
        LayoutBindError::Kind {
            layout: name("lobby"),
            window: name("player"),
            kind: "name entry",
        }
    );
    assert!(LobbyBinding::bind(&menu(), &widened(9, 255), Vec::new()).is_ok());
    assert_eq!(
        LobbyBinding::bind(&menu(), &widened(9, 256), Vec::new()).unwrap_err(),
        LayoutBindError::Kind {
            layout: name("lobby"),
            window: name("line"),
            kind: "line entry",
        }
    );
    // A lobby of no players' list and no chat binds neither, and leaves its send disabled.
    let quiet = LobbyMenu::new(LobbyMenuFields {
        players: None,
        chat: None,
        ..menu().fields().clone()
    })
    .unwrap();
    let bound = LobbyBinding::bind(&quiet, &layout(&[100]), Vec::new()).unwrap();
    assert_eq!(bound.window(LobbyControl::Players), None);
    assert_eq!(bound.window(LobbyControl::Line), None);
    assert!(bound.layout.windows()[10].disabled);
    // A session's host or map of a window of no text is refused, as is its players' list of
    // another kind; a lobby of no session binds none of its windows.
    let showing = |host: &str, players: &str| {
        let session = LobbySession {
            host: name(host),
            players: name(players),
            ..menu().fields().session.clone().unwrap()
        };
        let menu = LobbyMenu::new(LobbyMenuFields {
            session: Some(session),
            ..menu().fields().clone()
        })
        .unwrap();
        LobbyBinding::bind(&menu, &layout(&[100]), Vec::new()).unwrap_err()
    };
    let kind = |window: &str, kind| LayoutBindError::Kind {
        layout: name("lobby"),
        window: name(window),
        kind,
    };
    assert_eq!(showing("direct", "roster"), kind("direct", "text"));
    assert_eq!(showing("host_name", "root"), kind("root", "list box"));
    let hidden = LobbyMenu::new(LobbyMenuFields {
        session: None,
        ..menu().fields().clone()
    })
    .unwrap();
    let bound = LobbyBinding::bind(&hidden, &layout(&[100]), Vec::new()).unwrap();
    assert_eq!(bound.window(LobbyControl::Session), None);
    assert_eq!(bound.window(LobbyControl::SessionPlayers), None);
}
