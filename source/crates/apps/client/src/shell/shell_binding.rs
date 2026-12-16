use campfire_client_files::{LayoutFile, MenuAction, ShellFile, WindowKind};
use campfire_common::DeclaredName;

use crate::layout_bind_error::LayoutBindError;

/// The mode's shell, `client/shell.toml`, bound to its main menu's layout: the layout, each button
/// of no action disabled, the place of each drop-down, and of each button with its action, each
/// window found once, as the shell opens (shell.md, The shell file binds the menus).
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
/// hidden, or leave the shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BoundAction {
    Show(usize),
    Leave,
}

impl ShellBinding {
    /// The shell of `file`, `layout` the layout its main menu names; an error for a window the
    /// layout lacks.
    pub(crate) fn bind(file: &ShellFile, layout: &LayoutFile) -> Result<Self, LayoutBindError> {
        let menu = &file.main_menu;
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
                    MenuAction::Leave => BoundAction::Leave,
                };
                Ok(BoundButton {
                    window: place(&button.window)?,
                    action,
                })
            })
            .collect::<Result<Vec<_>, LayoutBindError>>()?;
        let mut windows = layout.windows().to_vec();
        for (at, window) in windows.iter_mut().enumerate() {
            if window.kind == WindowKind::Button && !buttons.iter().any(|bound| bound.window == at)
            {
                window.disabled = true;
            }
        }
        let layout = LayoutFile::new(layout.size(), windows)
            .expect("a layout of its own windows, some disabled, is a layout");
        Ok(Self {
            layout,
            menus,
            buttons,
        })
    }
}

#[cfg(test)]
pub(crate) mod samples {
    use std::num::NonZeroU16;

    use campfire_client_files::{
        ByState, LayoutFile, LayoutWindow, MainMenu, MenuAction, MenuButton, PixelRect, ShellFile,
        WindowKind,
    };
    use campfire_common::DeclaredName;

    pub(crate) fn name(text: &str) -> DeclaredName {
        DeclaredName::new(text).unwrap()
    }

    /// The main menu's layout, 800 by 600: its root; the drop-down `main` of the buttons
    /// `single`, `options` and `exit`; and the drop-down `single`, hidden, of its button `back`.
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
            };
        let windows = vec![
            window("root", None, WindowKind::Plain, false),
            window("main", Some(0), WindowKind::Plain, false),
            window("single", Some(1), WindowKind::Button, false),
            window("options", Some(1), WindowKind::Button, false),
            window("exit", Some(1), WindowKind::Button, false),
            window("single_menu", Some(0), WindowKind::Plain, true),
            window("back", Some(5), WindowKind::Button, false),
        ];
        let size = [800, 600].map(|edge| NonZeroU16::new(edge).unwrap());
        LayoutFile::new(size, windows).unwrap()
    }

    /// The shell of `layout`: `single` shows the single player's drop-down, `back` the main one,
    /// and `exit` leaves; `options` has no action.
    pub(crate) fn file() -> ShellFile {
        let button = |window: &str, action| MenuButton {
            window: name(window),
            action,
        };
        let main_menu = MainMenu::new(
            name("main_menu"),
            vec![name("main"), name("single_menu")],
            vec![
                button("single", MenuAction::Show(name("single_menu"))),
                button("back", MenuAction::Show(name("main"))),
                button("exit", MenuAction::Leave),
            ],
        )
        .unwrap();
        ShellFile { main_menu }
    }
}

#[cfg(test)]
mod tests {
    use campfire_client_files::{LayoutFile, LayoutWindow};
    use campfire_common::DeclaredName;

    use crate::layout_bind_error::LayoutBindError;
    use crate::shell::shell_binding::samples::{file, layout, name};
    use crate::shell::shell_binding::{BoundAction, BoundButton, ShellBinding};

    #[test]
    fn the_shell_binds_its_buttons_and_disables_one_of_no_action() {
        let bound = ShellBinding::bind(&file(), &layout()).unwrap();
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
                    window: 4,
                    action: BoundAction::Leave,
                },
            ]
        );
        // `options` alone, a button of no action, draws disabled; a plain window never does.
        let disabled: Vec<&str> = (bound.layout.windows().iter())
            .filter(|window| window.disabled)
            .filter_map(|window: &LayoutWindow| window.name.as_ref().map(DeclaredName::as_str))
            .collect();
        assert_eq!(disabled, ["options"]);
        let full = layout();
        let mut windows = full.windows().to_vec();
        windows.pop();
        let backless = LayoutFile::new(full.size(), windows).unwrap();
        assert_eq!(
            ShellBinding::bind(&file(), &backless).unwrap_err(),
            LayoutBindError::NoWindow {
                layout: name("main_menu"),
                window: name("back"),
            }
        );
    }
}
