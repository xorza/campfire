use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::install::Install;
use crate::zero_hour::rules::archive_layout::ArchiveLayout;

/// The window layouts of the game's shell, each with its path in the archives: its main menu, the
/// setup of a skirmish, the list of its maps, its options, its LAN lobby, and the window of a
/// game's info its lobby shows.
#[derive(Debug, Clone)]
pub(crate) struct ShellLayouts {
    pub(crate) main_menu: ArchiveLayout,
    pub(crate) setup: ArchiveLayout,
    pub(crate) map_list: ArchiveLayout,
    pub(crate) options: ArchiveLayout,
    pub(crate) lobby: ArchiveLayout,
    pub(crate) game_info: ArchiveLayout,
}

impl ShellLayouts {
    /// The install's `MainMenu.wnd`, `SkirmishGameOptionsMenu.wnd`, `SkirmishMapSelectMenu.wnd`,
    /// `OptionsMenu.wnd`, `LanLobbyMenu.wnd` and `GameInfoWindow.wnd` of `Window\Menus`, as the
    /// shell's screens load them.
    pub(crate) fn read(install: &Install) -> Result<Self, ZeroHourError> {
        Ok(Self {
            main_menu: ArchiveLayout::read(install, "menus\\mainmenu.wnd")?,
            setup: ArchiveLayout::read(install, "menus\\skirmishgameoptionsmenu.wnd")?,
            map_list: ArchiveLayout::read(install, "menus\\skirmishmapselectmenu.wnd")?,
            options: ArchiveLayout::read(install, "menus\\optionsmenu.wnd")?,
            lobby: ArchiveLayout::read(install, "menus\\lanlobbymenu.wnd")?,
            game_info: ArchiveLayout::read(install, "menus\\gameinfowindow.wnd")?,
        })
    }
}
