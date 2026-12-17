use campfire_common::DeclaredName;
use campfire_values::PackagePath;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::client_file::{ClientFile, ClientFormat};
use crate::client_path;
use crate::error::ShellFileError;
use crate::options_menu::OptionsMenu;
use crate::setup_menu::SetupMenu;

/// A mode's `client/shell.toml`: the shell the client opens with no session, its main menu, and
/// the setup of a match and the options menu its menu opens, if any; a mode of no file has no
/// shell (02-engine-core.md, The shell file binds the menus).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ShellFile {
    main_menu: MainMenu,
    #[serde(skip_serializing_if = "Option::is_none")]
    setup: Option<SetupMenu>,
    #[serde(skip_serializing_if = "Option::is_none")]
    options: Option<OptionsMenu>,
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
/// the shell's setup of a match or its options menu in the menu's place, or leave the shell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MenuAction {
    Show(DeclaredName),
    Setup,
    Options,
    Leave,
}

impl ShellFile {
    /// The shell of `main_menu`, `setup` and `options`; an error for a button that opens a setup
    /// or an options menu of none.
    pub fn new(
        main_menu: MainMenu,
        setup: Option<SetupMenu>,
        options: Option<OptionsMenu>,
    ) -> Result<Self, ShellFileError> {
        for button in &main_menu.buttons {
            match button.action {
                MenuAction::Setup if setup.is_none() => {
                    return Err(ShellFileError::NoSetup(button.window.clone()));
                }
                MenuAction::Options if options.is_none() => {
                    return Err(ShellFileError::NoOptions(button.window.clone()));
                }
                _ => {}
            }
        }
        Ok(Self {
            main_menu,
            setup,
            options,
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
        }
        let Fields {
            main_menu,
            setup,
            options,
        } = Fields::deserialize(deserializer)?;
        Self::new(main_menu, setup, options).map_err(D::Error::custom)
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
mod tests {
    use campfire_codec::Toml;

    use super::*;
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
        let file = ShellFile::new(menu, None, None).unwrap();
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
            ShellFile::new(menu, None, None).unwrap_err(),
            ShellFileError::NoSetup(name("button_skirmish"))
        );
        let options = vec![button("button_options", MenuAction::Options)];
        let menu = MainMenu::new(name("main_menu"), menus, options).unwrap();
        assert_eq!(
            ShellFile::new(menu.clone(), None, None).unwrap_err(),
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
        let file = ShellFile::new(menu, None, Some(options.clone())).unwrap();
        assert_eq!(file.options(), Some(&options));
        let text = Toml::write(&file);
        assert!(text.contains("action = \"options\""));
        assert_eq!(Toml::parse::<ShellFile>(&text).unwrap(), file);
        let refused = "[main_menu]\nlayout = \"main_menu\"\n\n[[main_menu.buttons]]\n\
                       window = \"b\"\naction = { show = \"nowhere\" }\n";
        assert!(Toml::parse::<ShellFile>(refused).is_err());
        assert_eq!(ShellFile::path().as_str(), "client/shell.toml");
    }
}
