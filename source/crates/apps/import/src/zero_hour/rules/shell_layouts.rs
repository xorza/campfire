use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::install::Install;
use crate::zero_hour::rules::archive_layout::ArchiveLayout;

/// The window layouts of the game's shell: its main menu, with its path in the archives.
#[derive(Debug, Clone)]
pub(crate) struct ShellLayouts {
    pub(crate) main_menu: ArchiveLayout,
}

impl ShellLayouts {
    /// The install's `Window\Menus\MainMenu.wnd`, as the shell's first screen loads it.
    pub(crate) fn read(install: &Install) -> Result<Self, ZeroHourError> {
        Ok(Self {
            main_menu: ArchiveLayout::read(install, "mainmenu.wnd")?,
        })
    }
}
