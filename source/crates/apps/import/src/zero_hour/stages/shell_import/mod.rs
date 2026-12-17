use std::collections::BTreeMap;

use campfire_client_files::{
    LayoutFile, MainMenu, MenuAction, MenuButton, ShellFile, ShellScreens,
};
use campfire_common::DeclaredName;

use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::rules::shell_layouts::ShellLayouts;
use crate::zero_hour::stages::layout_import::{self, LayoutImport};
use crate::zero_hour::stages::shell_import::lobby_import::LobbyImport;
use crate::zero_hour::stages::shell_import::options_import::{OptionsImport, OptionsSources};
use crate::zero_hour::stages::shell_import::setup_import::{SetupImport, SetupSources};

/// The shell: each layout by its name, and the shell's file, which names them (09-zero-hour.md,
/// Zero Hour's main menu is its own).
#[derive(Debug)]
pub(crate) struct ShellImport {
    pub(crate) layouts: BTreeMap<DeclaredName, LayoutFile>,
    pub(crate) file: ShellFile,
}

/// The main menu's drop-downs, `dropDownWindows`, the first the one `MainMenuInit` shows, the
/// others hidden until a button shows one.
const MENUS: [&str; 5] = [
    "MapBorder2",
    "MapBorder",
    "MapBorder1",
    "MapBorder3",
    "MapBorder4",
];

/// The buttons that show a drop-down, as `MainMenuSystem` shows each, those that open the
/// skirmish's setup, the options and the LAN lobby, and the one that leaves the game; every other
/// button does what the engine does not yet hold.
const SHOWS: [(&str, &str); 7] = [
    ("ButtonSinglePlayer", "MapBorder"),
    ("ButtonSingleBack", "MapBorder2"),
    ("ButtonMultiplayer", "MapBorder1"),
    ("ButtonMultiBack", "MapBorder2"),
    ("ButtonLoadReplay", "MapBorder3"),
    ("ButtonLoadReplayBack", "MapBorder2"),
    ("ButtonDiffBack", "MapBorder"),
];
const ACTIONS: [(&str, MenuAction); 4] = [
    ("ButtonSkirmish", MenuAction::Setup),
    ("ButtonOptions", MenuAction::Options),
    ("ButtonNetwork", MenuAction::Lobby),
    ("ButtonExit", MenuAction::Leave),
];

/// What the shell's menus offer: the skirmish's setup's picks, and the options' own settings.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ShellSources<'a> {
    pub(crate) setup: SetupSources<'a>,
    pub(crate) options: OptionsSources<'a>,
}

impl ShellImport {
    /// The shell of `layouts`, as the game opens its main menu: its first drop-down shown, the
    /// others hidden; its skirmish's setup picking of `sources`, its options' sliders taking the
    /// mode's own of them, and its LAN lobby.
    pub(crate) fn convert<F: Fn(&str) -> Option<ArchivePath>>(
        layouts: &ShellLayouts,
        sources: ShellSources<'_>,
        import: &mut LayoutImport<'_, F>,
    ) -> Result<Self, ZeroHourError> {
        let layout_name = DeclaredName::new("main_menu").expect("a layout's name is a name");
        let mut menu = layouts.main_menu.clone();
        for &own in &MENUS[1..] {
            menu.own_window(own)?.status.hidden = true;
        }
        let named = |own: &str| layout_import::window_name(own).expect("a menu's window is named");
        let shows = SHOWS.map(|(button, shown)| (button, MenuAction::Show(named(shown))));
        let buttons = (shows.into_iter().chain(ACTIONS))
            .map(|(button, action)| -> Result<MenuButton, ZeroHourError> {
                menu.own_window(button)?;
                Ok(MenuButton {
                    window: named(button),
                    action,
                })
            })
            .collect::<Result<_, _>>()?;
        let menus = MENUS.iter().map(|own| named(own)).collect();
        let main_menu = MainMenu::new(layout_name.clone(), menus, buttons)?;
        let SetupImport {
            layouts: mut converted,
            setup,
        } = SetupImport::convert(layouts, sources.setup, import)?;
        let options = OptionsImport::convert(layouts, sources.options, import)?;
        let lobby = LobbyImport::convert(layouts, import)?;
        converted.insert(layout_name, import.layout(&menu)?);
        converted.insert(options.name, options.layout);
        converted.insert(lobby.name, lobby.layout);
        let screens = ShellScreens {
            setup: Some(setup),
            options: Some(options.menu),
            lobby: Some(lobby.menu),
        };
        Ok(Self {
            layouts: converted,
            file: ShellFile::new(main_menu, screens)?,
        })
    }
}

pub(crate) mod lobby_import;
pub(crate) mod options_import;
pub(crate) mod setup_import;

#[cfg(test)]
mod tests;
