use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::install::Install;
use crate::zero_hour::rules::archive_layout::ArchiveLayout;

/// The window layouts the game shows as a match ends: the banner of a victory, of a defeat, and
/// the score screen, each with its path in the archives.
#[derive(Debug, Clone)]
pub(crate) struct EndLayouts {
    pub(crate) victory: ArchiveLayout,
    pub(crate) defeat: ArchiveLayout,
    pub(crate) score: ArchiveLayout,
}

impl EndLayouts {
    /// The install's `Window\Menus\Victorious.wnd`, `Defeat.wnd` and `ScoreScreen.wnd`, as
    /// `GameLogic`'s end and `ScoreScreenInit` load them.
    pub(crate) fn read(install: &Install) -> Result<Self, ZeroHourError> {
        Ok(Self {
            victory: ArchiveLayout::read(install, "menus\\victorious.wnd")?,
            defeat: ArchiveLayout::read(install, "menus\\defeat.wnd")?,
            score: ArchiveLayout::read(install, "menus\\scorescreen.wnd")?,
        })
    }
}
