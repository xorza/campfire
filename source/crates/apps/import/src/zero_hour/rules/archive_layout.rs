use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::wnd::wnd_file::WndFile;
use crate::zero_hour::install::Install;

/// A window layout of the archives and its path.
#[derive(Debug, Clone)]
pub(crate) struct ArchiveLayout {
    pub(crate) path: ArchivePath,
    pub(crate) file: WndFile,
}

impl ArchiveLayout {
    /// The install's layout `Window\Menus\<name>`, as the game's window manager loads it.
    pub(crate) fn read(install: &Install, name: &str) -> Result<Self, ZeroHourError> {
        let path = ArchivePath::of(&format!("window\\menus\\{name}"));
        let bytes = install.read(&path)?;
        match WndFile::read(&bytes) {
            Ok(file) => Ok(Self { path, file }),
            Err(error) => Err(ZeroHourError::Wnd { path, error }),
        }
    }
}
