use campfire_common::DeclaredName;
use campfire_values::PackagePath;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::client_file::{ClientFile, ClientFormat};
use crate::client_path;
use crate::error::ShellFileError;
use crate::lobby_menu::LobbyMenu;
use crate::options_menu::OptionsMenu;
use crate::setup_menu::SetupMenu;

/// A mode's `client/shell.toml`: the shell the client opens with no session, its main menu, and
/// the setup of a match, the options menu and the lobby its menu opens, if any; a mode of no file
/// has no shell (02-engine-core.md, The shell file binds the menus).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ShellFile {
    main_menu: MainMenu,
    #[serde(skip_serializing_if = "Option::is_none")]
    setup: Option<SetupMenu>,
    #[serde(skip_serializing_if = "Option::is_none")]
    options: Option<OptionsMenu>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lobby: Option<LobbyMenu>,
}

/// The screens a main menu opens, each of a shell that has it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShellScreens {
    pub setup: Option<SetupMenu>,
    pub options: Option<OptionsMenu>,
    pub lobby: Option<LobbyMenu>,
}

/// The main menu: its layout, its drop-downs, of which it shows one at a time, and the action of
/// each of its buttons that has one; a button of none draws disabled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MainMenu {
    layout: DeclaredName,
    menus: Vec<DeclaredName>,
    buttons: Vec<MenuButton>,
}

/// A button of the main menu: its window and what a click does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MenuButton {
    pub window: DeclaredName,
    pub action: MenuAction,
}

/// What a click on a menu's button does: show a drop-down of the menu, the others hidden, open
/// the shell's setup of a match, its options menu or its lobby in the menu's place, or leave the
/// shell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MenuAction {
    Show(DeclaredName),
    Setup,
    Options,
    Lobby,
    Leave,
}

impl ShellFile {
    /// The shell of `main_menu` and the `screens` it opens; an error for a button that opens a
    /// screen of none.
    pub fn new(main_menu: MainMenu, screens: ShellScreens) -> Result<Self, ShellFileError> {
        let ShellScreens {
            setup,
            options,
            lobby,
        } = screens;
        for button in &main_menu.buttons {
            let window = || button.window.clone();
            match button.action {
                MenuAction::Setup if setup.is_none() => {
                    return Err(ShellFileError::NoSetup(window()));
                }
                MenuAction::Options if options.is_none() => {
                    return Err(ShellFileError::NoOptions(window()));
                }
                MenuAction::Lobby if lobby.is_none() => {
                    return Err(ShellFileError::NoLobby(window()));
                }
                _ => {}
            }
        }
        let host = lobby
            .as_ref()
            .and_then(|lobby| lobby.fields().host.as_ref());
        if let Some(host) = host
            && setup.is_none()
        {
            return Err(ShellFileError::NoSetup(host.clone()));
        }
        Ok(Self {
            main_menu,
            setup,
            options,
            lobby,
        })
    }

    pub const fn main_menu(&self) -> &MainMenu {
        &self.main_menu
    }

    /// Its setup of a match, none of a shell that sets up none.
    pub const fn setup(&self) -> Option<&SetupMenu> {
        self.setup.as_ref()
    }

    /// Its options menu, none of a shell that sets no option.
    pub const fn options(&self) -> Option<&OptionsMenu> {
        self.options.as_ref()
    }

    /// Its lobby, none of a shell that lists no session.
    pub const fn lobby(&self) -> Option<&LobbyMenu> {
        self.lobby.as_ref()
    }

    /// Where a mode's package holds it.
    pub fn path() -> PackagePath {
        client_path::parse("client/shell.toml")
    }
}

impl MainMenu {
    /// The main menu of `layout`, its drop-downs `menus` and `buttons`; an error for a button that
    /// shows a window none of `menus`, for a window of two buttons, and for a drop-down named
    /// twice.
    pub fn new(
        layout: DeclaredName,
        menus: Vec<DeclaredName>,
        buttons: Vec<MenuButton>,
    ) -> Result<Self, ShellFileError> {
        for (at, menu) in menus.iter().enumerate() {
            if menus[..at].contains(menu) {
                return Err(ShellFileError::MenuTwice(menu.clone()));
            }
        }
        for (at, button) in buttons.iter().enumerate() {
            if buttons[..at]
                .iter()
                .any(|before| before.window == button.window)
            {
                return Err(ShellFileError::ButtonTwice(button.window.clone()));
            }
            if let MenuAction::Show(menu) = &button.action
                && !menus.contains(menu)
            {
                return Err(ShellFileError::NoMenu(menu.clone()));
            }
        }
        Ok(Self {
            layout,
            menus,
            buttons,
        })
    }

    pub const fn layout(&self) -> &DeclaredName {
        &self.layout
    }

    /// Its drop-downs, each once.
    pub fn menus(&self) -> &[DeclaredName] {
        &self.menus
    }

    /// Its buttons of an action, each window once.
    pub fn buttons(&self) -> &[MenuButton] {
        &self.buttons
    }
}

/// A package's file is untrusted, so a shell `new` refuses fails to read.
impl<'de> Deserialize<'de> for ShellFile {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            main_menu: MainMenu,
            #[serde(default)]
            setup: Option<SetupMenu>,
            #[serde(default)]
            options: Option<OptionsMenu>,
            #[serde(default)]
            lobby: Option<LobbyMenu>,
        }
        let Fields {
            main_menu,
            setup,
            options,
            lobby,
        } = Fields::deserialize(deserializer)?;
        let screens = ShellScreens {
            setup,
            options,
            lobby,
        };
        Self::new(main_menu, screens).map_err(D::Error::custom)
    }
}

/// A package's file is untrusted, so a menu `new` refuses fails to read.
impl<'de> Deserialize<'de> for MainMenu {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            layout: DeclaredName,
            #[serde(default)]
            menus: Vec<DeclaredName>,
            buttons: Vec<MenuButton>,
        }
        let Fields {
            layout,
            menus,
            buttons,
        } = Fields::deserialize(deserializer)?;
        Self::new(layout, menus, buttons).map_err(D::Error::custom)
    }
}

impl ClientFile for ShellFile {
    const FORMAT: ClientFormat = ClientFormat::Toml;
}

#[cfg(test)]
mod tests;
