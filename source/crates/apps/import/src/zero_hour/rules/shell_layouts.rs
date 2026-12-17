use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::install::Install;
use crate::zero_hour::rules::archive_layout::ArchiveLayout;

/// The window layouts of the game's shell, each with its path in the archives: its main menu, the
/// setup of a skirmish, the list of its maps, its options, and its LAN lobby.
#[derive(Debug, Clone)]
pub(crate) struct ShellLayouts {
    pub(crate) main_menu: ArchiveLayout,
    pub(crate) setup: ArchiveLayout,
    pub(crate) map_list: ArchiveLayout,
    pub(crate) options: ArchiveLayout,
    pub(crate) lobby: ArchiveLayout,
}

impl ShellLayouts {
    /// The install's `MainMenu.wnd`, `SkirmishGameOptionsMenu.wnd`, `SkirmishMapSelectMenu.wnd`,
    /// `OptionsMenu.wnd` and `LanLobbyMenu.wnd` of `Window\Menus`, as the shell's screens load
    /// them.
    pub(crate) fn read(install: &Install) -> Result<Self, ZeroHourError> {
        Ok(Self {
            main_menu: ArchiveLayout::read(install, "menus\\mainmenu.wnd")?,
            setup: ArchiveLayout::read(install, "menus\\skirmishgameoptionsmenu.wnd")?,
            map_list: ArchiveLayout::read(install, "menus\\skirmishmapselectmenu.wnd")?,
            options: ArchiveLayout::read(install, "menus\\optionsmenu.wnd")?,
            lobby: ArchiveLayout::read(install, "menus\\lanlobbymenu.wnd")?,
        })
    }
}
