use bevy::ecs::component::Component;
use bevy::ecs::resource::Resource;
use campfire_client_files::{LayoutFile, LobbyMenu, WindowKind};
use campfire_common::DeclaredName;
use campfire_protocol::{ChatText, PlayerName};

use crate::layout_bind_error::LayoutBindError;
use crate::shell::layout_places::{BoundKind, LayoutPlaces};
use crate::shell::shell_binding::ShellBinding;

/// The lobby of the mode's shell file bound to its layout: the layout, each button of no action
/// disabled, the window of its list of sessions and of each of its other controls, each found
/// once, and the name each of the mode's bots shows by, as the shell opens (02-engine-core.md, The
/// lobby is a screen of the shell).
#[derive(Resource, Debug)]
pub(crate) struct LobbyBinding {
    pub(crate) layout: LayoutFile,
    pub(crate) controls: Vec<BoundLobbyControl>,
    pub(crate) bots: Vec<ShownBot>,
}

/// A bot of the mode and the name it shows by, the text of its row of the setup
/// (05-protocol-spec.md, A listing names its players).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShownBot {
    pub(crate) name: DeclaredName,
    pub(crate) shown: String,
}

/// A window of the lobby that does something: its place in the layout, and what it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BoundLobbyControl {
    pub(crate) window: usize,
    pub(crate) control: LobbyControl,
}

/// What a window of the lobby does, on its entity: list the sessions, join the chosen one, go back
/// to the main menu, open the setup of a session the player hosts, show and take the player's name,
/// or empty it, list the players in the lobby, list its chat's lines, take the player's line, or
/// say it; or show the chosen session, its host's name, its map's, or its players.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LobbyControl {
    Sessions,
    Join,
    Back,
    Host,
    Name,
    ClearName,
    Players,
    Lines,
    Line,
    Say,
    Session,
    SessionHost,
    SessionMap,
    SessionPlayers,
}

impl LobbyBinding {
    /// The lobby `menu`, `layout` the layout it names, whose sessions show the mode's `bots` by
    /// their names; an error for a window the layout lacks or holds of another kind, for a
    /// name's or a line's entry that takes more than a name or a line holds, and for a host's or
    /// a map's window of no text.
    pub(crate) fn bind(
        menu: &LobbyMenu,
        layout: &LayoutFile,
        bots: Vec<ShownBot>,
    ) -> Result<Self, LayoutBindError> {
        let fields = menu.fields();
        let places = LayoutPlaces {
            name: &fields.layout,
            layout,
        };
        let sessions = places.of(&fields.sessions, BoundKind::ListBox)?;
        let bound = |window, control| BoundLobbyControl { window, control };
        let mut controls = vec![
            bound(sessions, LobbyControl::Sessions),
            bound(
                places.of(&fields.join, BoundKind::Button)?,
                LobbyControl::Join,
            ),
            bound(
                places.of(&fields.back, BoundKind::Button)?,
                LobbyControl::Back,
            ),
        ];
        if let Some(host) = &fields.host {
            controls.push(bound(
                places.of(host, BoundKind::Button)?,
                LobbyControl::Host,
            ));
        }
        let entry = |name, most_chars: usize, kind| {
            let entry = places.of(name, BoundKind::EntryField)?;
            let WindowKind::EntryField(field) = &layout.windows()[entry].kind else {
                unreachable!("an entry's window was found an entry field");
            };
            if usize::from(field.most_chars) > most_chars {
                return Err(LayoutBindError::Kind {
                    layout: fields.layout.clone(),
                    window: name.clone(),
                    kind,
                });
            }
            Ok(entry)
        };
        if let Some(name) = &fields.name {
            let at = entry(&name.entry, PlayerName::MOST_CHARS, "name entry")?;
            controls.push(bound(at, LobbyControl::Name));
            if let Some(clear) = &name.clear {
                let clear = places.of(clear, BoundKind::Button)?;
                controls.push(bound(clear, LobbyControl::ClearName));
            }
        }
        if let Some(players) = &fields.players {
            let players = places.of(players, BoundKind::ListBox)?;
            controls.push(bound(players, LobbyControl::Players));
        }
        if let Some(chat) = &fields.chat {
            let lines = places.of(&chat.lines, BoundKind::ListBox)?;
            controls.push(bound(lines, LobbyControl::Lines));
            let line = entry(&chat.entry, ChatText::MOST_CHARS, "line entry")?;
            controls.push(bound(line, LobbyControl::Line));
            if let Some(say) = &chat.send {
                let say = places.of(say, BoundKind::Button)?;
                controls.push(bound(say, LobbyControl::Say));
            }
        }
        if let Some(session) = &fields.session {
            let text = |name: &DeclaredName| {
                let at = places.place(name)?;
                if layout.windows()[at].text.is_none() {
                    return Err(LayoutBindError::Kind {
                        layout: fields.layout.clone(),
                        window: name.clone(),
                        kind: "text",
                    });
                }
                Ok(at)
            };
            controls.extend([
                bound(places.place(&session.window)?, LobbyControl::Session),
                bound(text(&session.host)?, LobbyControl::SessionHost),
                bound(text(&session.map)?, LobbyControl::SessionMap),
                bound(
                    places.of(&session.players, BoundKind::ListBox)?,
                    LobbyControl::SessionPlayers,
                ),
            ]);
        }
        let acts = |at| controls.iter().any(|bound| bound.window == at);
        Ok(Self {
            layout: ShellBinding::disabled_but(layout, acts),
            controls,
            bots,
        })
    }

    /// How many columns the list box of `control` has.
    pub(crate) fn columns(&self, control: LobbyControl) -> usize {
        let place = self.window(control).expect("a list's control is bound");
        match &self.layout.windows()[place].kind {
            WindowKind::ListBox(list) => list.columns.len(),
            _ => unreachable!("a list's window was bound a list box"),
        }
    }

    /// The name the mode's bot `name` shows by; none of a bot the setup offers no row of.
    pub(crate) fn bot_shown(&self, name: &DeclaredName) -> Option<&str> {
        let bot = self.bots.iter().find(|bot| bot.name == *name)?;
        Some(&bot.shown)
    }

    /// The place of the window of `control`, none of a control the lobby lacks.
    pub(crate) fn window(&self, control: LobbyControl) -> Option<usize> {
        let bound = self.controls.iter().find(|bound| bound.control == control);
        bound.map(|bound| bound.window)
    }
}

#[cfg(test)]
pub(crate) mod samples {
    use std::num::NonZeroU16;

    use campfire_client_files::{
        ByState, EntryChars, EntryField, LayoutFile, LayoutWindow, ListBox, LobbyChat, LobbyMenu,
        LobbyMenuFields, LobbyName, LobbySession, PixelRect, TextAlign, WindowKind, WindowText,
    };
    use campfire_common::DeclaredName;

    use crate::shell::lobby_binding::ShownBot;

    pub(crate) fn name(text: &str) -> DeclaredName {
        DeclaredName::new(text).unwrap()
    }

    /// The lobby's layout, 800 by 600: its root; the list `games`, of `columns` columns, of a
    /// text; the buttons `join`, `back` and `host`; the entry `player`, of 12 characters, and the
    /// button `clear`; the lists `people` and `lines`, of one column, the second following its
    /// last row; the entry `line`, of 100 characters, and the button `say`; the window `info`,
    /// hidden, of the texts `host_name` and `map_name` and the list `roster`, of two columns;
    /// and the button `direct`.
    pub(crate) fn layout(columns: &[u8]) -> LayoutFile {
        let window = |own: &str, kind: WindowKind| LayoutWindow {
            name: Some(name(own)),
            parent: (own != "root").then_some(0),
            rect: PixelRect::new(0, 0, 100, 100).unwrap(),
            text: (matches!(kind, WindowKind::ListBox(_) | WindowKind::EntryField(_))
                || own.ends_with("_name"))
            .then(|| WindowText {
                id: None,
                size: 10.0,
                align: TextAlign::Left(5),
                shadow_offset: [1, 1],
                colors: ByState::default(),
            }),
            kind,
            draws: ByState::default(),
            hidden: false,
            disabled: false,
            passes: false,
        };
        let list = |columns: &[u8], follows_end| {
            WindowKind::ListBox(Box::new(ListBox {
                selected: ByState::default(),
                columns: columns.to_vec(),
                rows_top: 0,
                row_gap: 0,
                scroll_bar: None,
                follows_end,
            }))
        };
        let entry = |most_chars| {
            WindowKind::EntryField(EntryField {
                most_chars,
                chars: EntryChars::Any,
            })
        };
        let windows = vec![
            window("root", WindowKind::Plain),
            window("games", list(columns, false)),
            window("join", WindowKind::Button),
            window("back", WindowKind::Button),
            window("host", WindowKind::Button),
            window("player", entry(12)),
            window("clear", WindowKind::Button),
            window("people", list(&[100], false)),
            window("lines", list(&[100], true)),
            window("line", entry(100)),
            window("say", WindowKind::Button),
            LayoutWindow {
                hidden: true,
                ..window("info", WindowKind::Plain)
            },
            LayoutWindow {
                parent: Some(11),
                ..window("host_name", WindowKind::Plain)
            },
            LayoutWindow {
                parent: Some(11),
                ..window("map_name", WindowKind::Plain)
            },
            LayoutWindow {
                parent: Some(11),
                ..window("roster", list(&[15, 85], false))
            },
            window("direct", WindowKind::Button),
        ];
        let size = [800, 600].map(|edge| NonZeroU16::new(edge).unwrap());
        LayoutFile::new(size, windows).unwrap()
    }

    /// The lobby of `layout`: `games` lists the sessions, `join` joins, `back` goes back and `host`
    /// opens the setup to host, `player` takes the player's name and `clear` empties it, `people`
    /// lists the players, `lines` the chat's lines, `line` takes the player's and `say` says it,
    /// `info` shows the chosen session, its host's name in `host_name`, its map's in `map_name` and
    /// its players in `roster`; `direct` has no action.
    pub(crate) fn menu() -> LobbyMenu {
        LobbyMenu::new(LobbyMenuFields {
            layout: name("lobby"),
            sessions: name("games"),
            join: name("join"),
            back: name("back"),
            host: Some(name("host")),
            name: Some(LobbyName {
                entry: name("player"),
                clear: Some(name("clear")),
            }),
            players: Some(name("people")),
            chat: Some(LobbyChat {
                lines: name("lines"),
                entry: name("line"),
                send: Some(name("say")),
            }),
            session: Some(LobbySession {
                window: name("info"),
                host: name("host_name"),
                map: name("map_name"),
                players: name("roster"),
            }),
        })
        .unwrap()
    }

    /// The mode's bots `easy` and `hard`, shown as `Easy Bot` and `Hard Bot`.
    pub(crate) fn bots() -> Vec<ShownBot> {
        [("easy", "Easy Bot"), ("hard", "Hard Bot")]
            .map(|(bot, shown)| ShownBot {
                name: name(bot),
                shown: shown.to_owned(),
            })
            .into()
    }
}

#[cfg(test)]
mod tests;
