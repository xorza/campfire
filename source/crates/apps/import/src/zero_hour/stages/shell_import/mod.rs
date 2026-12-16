use std::collections::BTreeMap;

use campfire_client_files::{LayoutFile, MainMenu, MenuAction, MenuButton, ShellFile};
use campfire_common::DeclaredName;

use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::wnd::wnd_file::WndWindow;
use crate::zero_hour::rules::archive_layout::ArchiveLayout;
use crate::zero_hour::rules::shell_layouts::ShellLayouts;
use crate::zero_hour::stages::layout_import::{self, LayoutImport};

/// The shell: each layout by its name, and the shell's file, which names them (shell.md, Zero
/// Hour's main menu is its own).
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

/// The buttons that show a drop-down, as `MainMenuSystem` shows each, and the one that leaves the
/// game; every other button does what the engine does not yet hold.
const SHOWS: [(&str, &str); 7] = [
    ("ButtonSinglePlayer", "MapBorder"),
    ("ButtonSingleBack", "MapBorder2"),
    ("ButtonMultiplayer", "MapBorder1"),
    ("ButtonMultiBack", "MapBorder2"),
    ("ButtonLoadReplay", "MapBorder3"),
    ("ButtonLoadReplayBack", "MapBorder2"),
    ("ButtonDiffBack", "MapBorder"),
];
const LEAVE: &str = "ButtonExit";

impl ShellImport {
    /// The shell of `layouts`, as the game opens its main menu: its first drop-down shown, the
    /// others hidden.
    pub(crate) fn convert<F: Fn(&str) -> Option<ArchivePath>>(
        layouts: &ShellLayouts,
        import: &mut LayoutImport<'_, F>,
    ) -> Result<Self, ZeroHourError> {
        let layout_name = DeclaredName::new("main_menu").expect("a layout's name is a name");
        let mut menu = layouts.main_menu.clone();
        for &own in &MENUS[1..] {
            Self::window(&mut menu, own)?.status.hidden = true;
        }
        let named = |own: &str| layout_import::window_name(own).expect("a menu's window is named");
        let mut buttons: Vec<MenuButton> = SHOWS
            .iter()
            .map(|&(button, shown)| -> Result<MenuButton, ZeroHourError> {
                Self::window(&mut menu, button)?;
                Ok(MenuButton {
                    window: named(button),
                    action: MenuAction::Show(named(shown)),
                })
            })
            .collect::<Result<_, _>>()?;
        Self::window(&mut menu, LEAVE)?;
        buttons.push(MenuButton {
            window: named(LEAVE),
            action: MenuAction::Leave,
        });
        let menus = MENUS.iter().map(|own| named(own)).collect();
        let main_menu = MainMenu::new(layout_name.clone(), menus, buttons)?;
        let mut converted = BTreeMap::new();
        converted.insert(layout_name, import.layout(&menu)?);
        Ok(Self {
            layouts: converted,
            file: ShellFile { main_menu },
        })
    }

    /// The main menu's window of the own name `own`; an error when `layout` lacks it.
    fn window<'a>(
        layout: &'a mut ArchiveLayout,
        own: &str,
    ) -> Result<&'a mut WndWindow, ZeroHourError> {
        let path = layout.path.clone();
        layout
            .file
            .window_mut(&format!("MainMenu.wnd:{own}"))
            .ok_or_else(|| ZeroHourError::NoWindow {
                path,
                window: own.to_owned(),
            })
    }
}

#[cfg(test)]
mod tests;
