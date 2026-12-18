use campfire_client_files::{LayoutFile, MainMenu, MenuAction, WindowKind};
use campfire_common::DeclaredName;

use crate::layout_bind_error::LayoutBindError;

/// The main menu of the mode's shell, `client/shell.toml`, bound to its layout: the layout, each
/// button of no action disabled, the place of each drop-down, and of each button with its action,
/// each window found once, as the shell opens (02-engine-core.md, The shell file binds the menus).
#[derive(Debug)]
pub(crate) struct ShellBinding {
    pub(crate) layout: LayoutFile,
    pub(crate) menus: Vec<usize>,
    pub(crate) buttons: Vec<BoundButton>,
}

/// A button of the main menu: its window's place, and its action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BoundButton {
    pub(crate) window: usize,
    pub(crate) action: BoundAction,
}

/// What a click on a button does: show the drop-down at a place among the menu's, the others
/// hidden, open the setup of a match, the options menu or the lobby, or leave the shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BoundAction {
    Show(usize),
    Setup,
    Options,
    Lobby,
    Leave,
}

impl ShellBinding {
    /// The main menu `menu`, `layout` the layout it names; an error for a window the layout
    /// lacks.
    pub(crate) fn bind(menu: &MainMenu, layout: &LayoutFile) -> Result<Self, LayoutBindError> {
        let name = menu.layout();
        let place = |window: &DeclaredName| {
            layout
                .place_of(window.as_str())
                .ok_or_else(|| LayoutBindError::NoWindow {
                    layout: name.clone(),
                    window: window.clone(),
                })
        };
        let menus = (menu.menus().iter())
            .map(place)
            .collect::<Result<Vec<_>, _>>()?;
        let buttons = (menu.buttons().iter())
            .map(|button| {
                let action = match &button.action {
                    MenuAction::Show(shown) => {
                        let at = (menu.menus().iter())
                            .position(|of| of == shown)
                            .expect("a shell file's button shows one of its menus");
                        BoundAction::Show(at)
                    }
                    MenuAction::Setup => BoundAction::Setup,
                    MenuAction::Options => BoundAction::Options,
                    MenuAction::Lobby => BoundAction::Lobby,
                    MenuAction::Leave => BoundAction::Leave,
                };
                Ok(BoundButton {
                    window: place(&button.window)?,
                    action,
                })
            })
            .collect::<Result<Vec<_>, LayoutBindError>>()?;
        let acts = |at| buttons.iter().any(|bound| bound.window == at);
        Ok(Self {
            layout: Self::disabled_but(layout, acts),
            menus,
            buttons,
        })
    }

    /// `layout`, each of its buttons whose place `acts` does not take disabled, as one that does
    /// nothing.
    pub(super) fn disabled_but(layout: &LayoutFile, acts: impl Fn(usize) -> bool) -> LayoutFile {
        let mut windows = layout.windows().to_vec();
        for (at, window) in windows.iter_mut().enumerate() {
            if window.kind == WindowKind::Button && !acts(at) {
                window.disabled = true;
            }
        }
        LayoutFile::new(layout.size(), windows)
            .expect("a layout of its own windows, some disabled, is a layout")
    }
}

#[cfg(test)]
pub(crate) mod samples {
    use std::num::NonZeroU16;

    use campfire_client_files::{
        ByState, LayoutFile, LayoutWindow, MainMenu, MenuAction, MenuButton, PixelRect, WindowKind,
    };
    use campfire_common::DeclaredName;

    pub(crate) fn name(text: &str) -> DeclaredName {
        DeclaredName::new(text).unwrap()
    }

    /// The main menu's layout, 800 by 600: its root; the drop-down `main` of the buttons
    /// `single`, `options` and `exit`; the drop-down `single_menu`, hidden, of its buttons `back`
    /// and `skirmish`; and the buttons `credits` and `network` of the main drop-down.
    pub(crate) fn layout() -> LayoutFile {
        let window =
            |own: &str, parent: Option<u16>, kind: WindowKind, hidden: bool| LayoutWindow {
                name: Some(name(own)),
                parent,
                rect: PixelRect::new(0, 0, 10, 10).unwrap(),
                kind,
                draws: ByState::default(),
                text: None,
                hidden,
                disabled: false,
                passes: false,
            };
        let windows = vec![
            window("root", None, WindowKind::Plain, false),
            window("main", Some(0), WindowKind::Plain, false),
            window("single", Some(1), WindowKind::Button, false),
            window("options", Some(1), WindowKind::Button, false),
            window("exit", Some(1), WindowKind::Button, false),
            window("single_menu", Some(0), WindowKind::Plain, true),
            window("back", Some(5), WindowKind::Button, false),
            window("skirmish", Some(5), WindowKind::Button, false),
            window("credits", Some(1), WindowKind::Button, false),
            window("network", Some(1), WindowKind::Button, false),
        ];
        let size = [800, 600].map(|edge| NonZeroU16::new(edge).unwrap());
        LayoutFile::new(size, windows).unwrap()
    }

    /// The main menu of `layout`: `single` shows the single player's drop-down, `back` the main
    /// one, `skirmish` opens the setup, `options` the options menu, `network` the lobby, and
    /// `exit` leaves; `credits` has no action.
    pub(crate) fn menu() -> MainMenu {
        let button = |window: &str, action| MenuButton {
            window: name(window),
            action,
        };
        MainMenu::new(
            name("main_menu"),
            vec![name("main"), name("single_menu")],
            vec![
                button("single", MenuAction::Show(name("single_menu"))),
                button("back", MenuAction::Show(name("main"))),
                button("skirmish", MenuAction::Setup),
                button("options", MenuAction::Options),
                button("network", MenuAction::Lobby),
                button("exit", MenuAction::Leave),
            ],
        )
        .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use campfire_client_files::{LayoutFile, LayoutWindow};
    use campfire_common::DeclaredName;

    use crate::layout_bind_error::LayoutBindError;
    use crate::shell::shell_binding::samples::{layout, menu, name};
    use crate::shell::shell_binding::{BoundAction, BoundButton, ShellBinding};

    #[test]
    fn the_shell_binds_its_buttons_and_disables_one_of_no_action() {
        let bound = ShellBinding::bind(&menu(), &layout()).unwrap();
        assert_eq!(bound.menus, [1, 5]);
        assert_eq!(
            bound.buttons,
            [
                BoundButton {
                    window: 2,
                    action: BoundAction::Show(1),
                },
                BoundButton {
                    window: 6,
                    action: BoundAction::Show(0),
                },
                BoundButton {
                    window: 7,
                    action: BoundAction::Setup,
                },
                BoundButton {
                    window: 3,
                    action: BoundAction::Options,
                },
                BoundButton {
                    window: 9,
                    action: BoundAction::Lobby,
                },
                BoundButton {
                    window: 4,
                    action: BoundAction::Leave,
                },
            ]
        );
        // `credits` alone, a button of no action, draws disabled; a plain window never does.
        let disabled: Vec<&str> = (bound.layout.windows().iter())
            .filter(|window| window.disabled)
            .filter_map(|window: &LayoutWindow| window.name.as_ref().map(DeclaredName::as_str))
            .collect();
        assert_eq!(disabled, ["credits"]);
        let full = layout();
        let mut windows = full.windows().to_vec();
        windows.remove(6);
        let backless = LayoutFile::new(full.size(), windows).unwrap();
        assert_eq!(
            ShellBinding::bind(&menu(), &backless).unwrap_err(),
            LayoutBindError::NoWindow {
                layout: name("main_menu"),
                window: name("back"),
            }
        );
    }
}
