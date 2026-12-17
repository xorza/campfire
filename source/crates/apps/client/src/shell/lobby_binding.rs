use bevy::ecs::component::Component;
use bevy::ecs::resource::Resource;
use campfire_client_files::{LayoutFile, LobbyMenu, WindowKind};

use crate::layout_bind_error::LayoutBindError;
use crate::shell::layout_places::{BoundKind, LayoutPlaces};
use crate::shell::shell_binding::ShellBinding;

/// The lobby of the mode's shell file bound to its layout: the layout, each button of no action
/// disabled, the window of its list of sessions and of each of its buttons, each found once, and
/// how many columns the list has, as the shell opens (02-engine-core.md, The lobby is a screen of the
/// shell).
#[derive(Resource, Debug)]
pub(crate) struct LobbyBinding {
    pub(crate) layout: LayoutFile,
    pub(crate) controls: [BoundLobbyControl; 3],
    pub(crate) columns: usize,
}

/// A window of the lobby that does something: its place in the layout, and what it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BoundLobbyControl {
    pub(crate) window: usize,
    pub(crate) control: LobbyControl,
}

/// What a window of the lobby does, on its entity: list the sessions, join the chosen one, or go
/// back to the main menu.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LobbyControl {
    Sessions,
    Join,
    Back,
}

impl LobbyBinding {
    /// The lobby `menu`, `layout` the layout it names; an error for a window the layout lacks or
    /// holds of another kind.
    pub(crate) fn bind(menu: &LobbyMenu, layout: &LayoutFile) -> Result<Self, LayoutBindError> {
        let fields = menu.fields();
        let places = LayoutPlaces {
            name: &fields.layout,
            layout,
        };
        let sessions = places.of(&fields.sessions, BoundKind::ListBox)?;
        let WindowKind::ListBox(list) = &layout.windows()[sessions].kind else {
            unreachable!("the sessions' window was found a list box");
        };
        let bound = |window, control| BoundLobbyControl { window, control };
        let controls = [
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
        let acts = |at| controls.iter().any(|bound| bound.window == at);
        Ok(Self {
            layout: ShellBinding::disabled_but(layout, acts),
            controls,
            columns: list.columns.len(),
        })
    }

    /// The place of the window of `control`.
    pub(crate) fn window(&self, control: LobbyControl) -> usize {
        let bound = self.controls.iter().find(|bound| bound.control == control);
        bound.expect("a lobby binds each control").window
    }
}

#[cfg(test)]
pub(crate) mod samples {
    use std::num::NonZeroU16;

    use campfire_client_files::{
        ByState, LayoutFile, LayoutWindow, ListBox, LobbyMenu, LobbyMenuFields, PixelRect,
        TextAlign, WindowKind, WindowText,
    };
    use campfire_common::DeclaredName;

    pub(crate) fn name(text: &str) -> DeclaredName {
        DeclaredName::new(text).unwrap()
    }

    /// The lobby's layout, 800 by 600: its root; the list `games`, of `columns` columns, of a
    /// text; and the buttons `join`, `back` and `host`.
    pub(crate) fn layout(columns: &[u8]) -> LayoutFile {
        let window = |own: &str, kind: WindowKind| LayoutWindow {
            name: Some(name(own)),
            parent: (own != "root").then_some(0),
            rect: PixelRect::new(0, 0, 100, 100).unwrap(),
            text: matches!(kind, WindowKind::ListBox(_)).then(|| WindowText {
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
        let list = ListBox {
            selected: ByState::default(),
            columns: columns.to_vec(),
            rows_top: 0,
            row_gap: 0,
            scroll_bar: None,
        };
        let windows = vec![
            window("root", WindowKind::Plain),
            window("games", WindowKind::ListBox(Box::new(list))),
            window("join", WindowKind::Button),
            window("back", WindowKind::Button),
            window("host", WindowKind::Button),
        ];
        let size = [800, 600].map(|edge| NonZeroU16::new(edge).unwrap());
        LayoutFile::new(size, windows).unwrap()
    }

    /// The lobby of `layout`: `games` lists the sessions, `join` joins and `back` goes back;
    /// `host` has no action.
    pub(crate) fn menu() -> LobbyMenu {
        LobbyMenu::new(LobbyMenuFields {
            layout: name("lobby"),
            sessions: name("games"),
            join: name("join"),
            back: name("back"),
        })
        .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use campfire_client_files::{LobbyMenu, LobbyMenuFields};
    use campfire_common::DeclaredName;

    use crate::layout_bind_error::LayoutBindError;
    use crate::shell::lobby_binding::samples::{layout, menu, name};
    use crate::shell::lobby_binding::{BoundLobbyControl, LobbyBinding, LobbyControl};

    #[test]
    fn the_lobby_binds_its_list_and_buttons_and_disables_a_button_of_no_action() {
        let bound = LobbyBinding::bind(&menu(), &layout(&[60, 40])).unwrap();
        let control = |window, control| BoundLobbyControl { window, control };
        assert_eq!(
            bound.controls,
            [
                control(1, LobbyControl::Sessions),
                control(2, LobbyControl::Join),
                control(3, LobbyControl::Back),
            ]
        );
        assert_eq!(bound.columns, 2);
        assert_eq!(bound.window(LobbyControl::Back), 3);
        let disabled: Vec<&str> = (bound.layout.windows().iter())
            .filter(|window| window.disabled)
            .filter_map(|window| window.name.as_ref().map(DeclaredName::as_str))
            .collect();
        assert_eq!(disabled, ["host"]);
        // A list of a button's window, or a window the layout lacks, is refused.
        for (sessions, refused) in [
            (
                "host",
                LayoutBindError::Kind {
                    layout: name("lobby"),
                    window: name("host"),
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
            let bound = LobbyBinding::bind(&menu, &layout(&[100]));
            assert_eq!(bound.unwrap_err(), refused);
        }
    }
}
