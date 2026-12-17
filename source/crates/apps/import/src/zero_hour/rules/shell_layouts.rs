use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::install::Install;
use crate::zero_hour::rules::archive_layout::ArchiveLayout;

/// The window layouts of the game's shell, each with its path in the archives: its main menu, the
/// setup of a skirmish, and the list of its maps.
#[derive(Debug, Clone)]
pub(crate) struct ShellLayouts {
    pub(crate) main_menu: ArchiveLayout,
    pub(crate) setup: ArchiveLayout,
    pub(crate) map_list: ArchiveLayout,
}

impl ShellLayouts {
    /// The install's `MainMenu.wnd`, `SkirmishGameOptionsMenu.wnd` and
    /// `SkirmishMapSelectMenu.wnd` of `Window\Menus`, as the shell's screens load them.
    pub(crate) fn read(install: &Install) -> Result<Self, ZeroHourError> {
        Ok(Self {
            main_menu: ArchiveLayout::read(install, "mainmenu.wnd")?,
            setup: ArchiveLayout::read(install, "skirmishgameoptionsmenu.wnd")?,
            map_list: ArchiveLayout::read(install, "skirmishmapselectmenu.wnd")?,
        })
    }
}
